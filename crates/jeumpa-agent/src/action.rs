//! Loop pemilih tindakan: baca keadaan, pilih satu langkah, jalankan, catat.
//!
//! Pemilih ini berbasis aturan, bukan model terlatih. Setiap langkah dipilih
//! dari audit log yang sudah ada: transaksi terbuka, transaksi yang sudah
//! di-approve tetapi belum diterapkan, sisa rencana, atau berhenti. Karena
//! keadaan dibaca dari disk, loop bisa dihentikan dan dilanjutkan tanpa
//! mengulang rencana yang sudah dipakai.
//!
//! Persetujuan datang dari aturan `Policy`, bukan dari manusia: reviewer
//! adalah nama yang tercatat, dan hanya jalur di dalam daftar izin serta
//! perubahan di bawah batas byte yang di-approve. Sisanya ditolak dan tetap
//! tidak menyentuh berkas kerja.
//!
//! Modul ini tidak menyentuh jalur keputusan Fase 6 (`jeumpa-serve`).

use crate::agent::{Agent, Operation, Plan};
use crate::AgentError;
use std::collections::BTreeSet;

/// Aturan pemilih. Bukan model; setiap keputusan bisa dibaca dari kode ini.
#[derive(Clone, Debug)]
pub struct Policy {
    /// Nama yang dicatat pada review otomatis.
    pub reviewer: String,
    /// Prefiks jalur yang boleh di-approve. Daftar kosong berarti tidak ada.
    pub allow: Vec<String>,
    /// Batas total byte isi baru dalam satu rencana.
    pub max_change_bytes: usize,
    /// Batas jumlah langkah (propose, review, apply) dalam satu kali jalan.
    pub max_steps: usize,
}

impl Policy {
    /// Aturan baru dengan batas bawaan: 16 KiB per rencana, 16 langkah.
    pub fn new(reviewer: impl Into<String>, allow: Vec<String>) -> Self {
        Self {
            reviewer: reviewer.into(),
            allow,
            max_change_bytes: 16 * 1024,
            max_steps: 16,
        }
    }

    /// Mengganti batas langkah.
    pub fn with_max_steps(mut self, max_steps: usize) -> Self {
        self.max_steps = max_steps;
        self
    }

    /// Mengganti batas byte isi baru.
    pub fn with_max_change_bytes(mut self, max_change_bytes: usize) -> Self {
        self.max_change_bytes = max_change_bytes;
        self
    }

    /// Alasan penolakan, atau `None` bila rencana boleh di-approve.
    pub fn refusal(&self, plan: &Plan) -> Option<String> {
        if plan.operations.is_empty() {
            return Some(String::from("empty plan"));
        }
        let mut bytes = 0usize;
        for operation in &plan.operations {
            let path = operation.path();
            if !self.allows(path) {
                return Some(format!("path `{path}` is outside the allow list"));
            }
            if let Operation::Write { content, .. } = operation {
                bytes += content.len();
            }
        }
        if bytes > self.max_change_bytes {
            return Some(format!(
                "change is {bytes} bytes, above the {} byte limit",
                self.max_change_bytes
            ));
        }
        None
    }

    fn allows(&self, path: &str) -> bool {
        self.allow.iter().any(|prefix| {
            let prefix = prefix.trim_end_matches('/');
            !prefix.is_empty() && (path == prefix || path.starts_with(&format!("{prefix}/")))
        })
    }
}

/// Satu langkah yang dipilih loop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Membuat usul dari rencana ke-`index`.
    Propose {
        /// Indeks rencana di daftar yang diberikan.
        index: usize,
    },
    /// Mencatat review untuk transaksi terbuka.
    Review {
        /// Id transaksi.
        txn: String,
        /// `true` berarti approve.
        approve: bool,
        /// Alasan keputusan.
        reason: String,
    },
    /// Menerapkan transaksi yang sudah di-approve.
    Apply {
        /// Id transaksi.
        txn: String,
    },
    /// Berhenti, dengan alasan.
    Stop {
        /// Alasan berhenti.
        reason: String,
    },
}

impl Action {
    /// Id transaksi yang disentuh, atau `-` bila tidak ada.
    pub fn txn(&self) -> &str {
        match self {
            Self::Review { txn, .. } | Self::Apply { txn } => txn,
            Self::Propose { .. } | Self::Stop { .. } => "-",
        }
    }

    /// Satu baris untuk audit log.
    pub fn detail(&self) -> String {
        match self {
            Self::Propose { index } => format!("action=propose index={index}"),
            Self::Review {
                approve, reason, ..
            } => format!(
                "action=review decision={} reason={reason}",
                if *approve { "approve" } else { "reject" }
            ),
            Self::Apply { .. } => String::from("action=apply"),
            Self::Stop { reason } => format!("action=stop reason={reason}"),
        }
    }
}

/// Loop yang memilih dan menjalankan satu langkah pada satu waktu.
pub struct ActionLoop {
    agent: Agent,
    plans: Vec<String>,
    policy: Policy,
    next_plan: usize,
    steps: usize,
}

impl ActionLoop {
    /// Membuka akar sandbox dan melanjutkan dari audit log yang sudah ada.
    ///
    /// Indeks rencana berikutnya dibaca dari catatan `select` sebelumnya,
    /// jadi rencana yang sudah dipakai tidak diusulkan dua kali.
    pub fn open(
        root: impl AsRef<std::path::Path>,
        plans: Vec<String>,
        policy: Policy,
    ) -> Result<Self, AgentError> {
        let reviewer = policy.reviewer.trim();
        if reviewer.is_empty() {
            return Err(AgentError::Plan(String::from(
                "loop butuh nama reviewer yang tidak kosong",
            )));
        }
        if reviewer.chars().any(char::is_control) {
            return Err(AgentError::Plan(String::from(
                "nama reviewer tidak boleh memuat karakter kontrol",
            )));
        }
        if policy.max_steps == 0 {
            return Err(AgentError::Plan(String::from(
                "loop butuh batas langkah lebih dari 0",
            )));
        }
        let agent = Agent::open(root)?;
        let mut next_plan = 0;
        for record in agent.records() {
            if record.action != "select" {
                continue;
            }
            let index = record
                .detail
                .split_whitespace()
                .find_map(|token| token.strip_prefix("index="))
                .and_then(|value| value.parse::<usize>().ok());
            if let Some(index) = index {
                next_plan = next_plan.max(index + 1);
            }
        }
        Ok(Self {
            agent,
            plans,
            policy,
            next_plan,
            steps: 0,
        })
    }

    /// Agen di balik loop, untuk membaca audit dan berkas.
    pub fn agent(&self) -> &Agent {
        &self.agent
    }

    /// Jumlah langkah yang sudah dijalankan pada sesi ini.
    pub fn steps(&self) -> usize {
        self.steps
    }

    /// Memilih langkah berikutnya tanpa menjalankannya.
    pub fn select(&self) -> Result<Action, AgentError> {
        if self.steps >= self.policy.max_steps {
            return Ok(Action::Stop {
                reason: String::from("step budget reached"),
            });
        }
        let records = self.agent.records();
        let mut decided: BTreeSet<&str> = BTreeSet::new();
        let mut approved: BTreeSet<&str> = BTreeSet::new();
        let mut applied: BTreeSet<&str> = BTreeSet::new();
        for record in records {
            match record.action.as_str() {
                "review" => {
                    decided.insert(record.txn.as_str());
                    if record.detail.starts_with("approve reviewer=") {
                        approved.insert(record.txn.as_str());
                    }
                }
                "apply" => {
                    applied.insert(record.txn.as_str());
                }
                _ => {}
            }
        }

        // 1. Transaksi tertua yang belum direview: pilih approve atau reject.
        if let Some(record) = records
            .iter()
            .find(|record| record.action == "plan" && !decided.contains(record.txn.as_str()))
        {
            let plan = self.agent.pending_plan(&record.txn)?.ok_or_else(|| {
                AgentError::State(format!(
                    "transaksi `{}` ada di audit tetapi rencananya tidak ditemukan",
                    record.txn
                ))
            })?;
            return Ok(match self.policy.refusal(&plan) {
                None => Action::Review {
                    txn: record.txn.clone(),
                    approve: true,
                    reason: String::from("within policy"),
                },
                Some(reason) => Action::Review {
                    txn: record.txn.clone(),
                    approve: false,
                    reason,
                },
            });
        }

        // 2. Transaksi yang sudah di-approve tetapi belum diterapkan.
        if let Some(txn) = approved
            .iter()
            .find(|txn| !applied.contains(*txn))
            .map(|txn| (*txn).to_string())
        {
            return Ok(Action::Apply { txn });
        }

        // 3. Sisa rencana, atau berhenti.
        if self.next_plan < self.plans.len() {
            return Ok(Action::Propose {
                index: self.next_plan,
            });
        }
        Ok(Action::Stop {
            reason: String::from("no more plans"),
        })
    }

    /// Menjalankan satu langkah dan mencatat pilihannya ke audit.
    pub fn step(&mut self) -> Result<Action, AgentError> {
        let action = self.select()?;
        if matches!(action, Action::Stop { .. }) {
            return Ok(action);
        }
        self.agent.note("select", action.txn(), &action.detail())?;
        match &action {
            Action::Propose { index } => {
                let plan = self
                    .plans
                    .get(*index)
                    .ok_or_else(|| AgentError::Plan(format!("rencana ke-{index} tidak ada")))?;
                self.agent.propose(plan)?;
                self.next_plan = index + 1;
            }
            Action::Review { txn, approve, .. } => {
                self.agent.review(txn, *approve, &self.policy.reviewer)?;
            }
            Action::Apply { txn } => {
                self.agent.apply(txn)?;
            }
            Action::Stop { .. } => unreachable!("stop returns above"),
        }
        self.steps += 1;
        Ok(action)
    }

    /// Menjalankan langkah sampai berhenti.
    pub fn run(&mut self) -> Result<Vec<Action>, AgentError> {
        let mut actions = Vec::new();
        loop {
            let action = self.step()?;
            let stop = matches!(action, Action::Stop { .. });
            actions.push(action);
            if stop {
                return Ok(actions);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Policy;
    use crate::agent::{Operation, Plan};

    fn plan(paths: &[(&str, &str)]) -> Plan {
        Plan {
            operations: paths
                .iter()
                .map(|(path, content)| Operation::Write {
                    path: (*path).to_string(),
                    content: (*content).to_string(),
                })
                .collect(),
        }
    }

    #[test]
    fn allow_list_matches_whole_segments_only() {
        let policy = Policy::new("policy-agent", vec![String::from("docs/")]);
        assert!(policy.refusal(&plan(&[("docs/a.md", "x\n")])).is_none());
        assert!(policy.refusal(&plan(&[("docs-old/a.md", "x\n")])).is_some());
        assert!(policy.refusal(&plan(&[("docsx.md", "x\n")])).is_some());
    }

    #[test]
    fn an_empty_allow_list_approves_nothing() {
        let policy = Policy::new("policy-agent", Vec::new());
        assert!(policy.refusal(&plan(&[("docs/a.md", "x\n")])).is_some());
    }

    #[test]
    fn a_change_above_the_byte_limit_is_refused() {
        let policy =
            Policy::new("policy-agent", vec![String::from("docs")]).with_max_change_bytes(4);
        assert!(policy.refusal(&plan(&[("docs/a.md", "1234\n")])).is_some());
        assert!(policy.refusal(&plan(&[("docs/a.md", "12\n")])).is_none());
    }
}
