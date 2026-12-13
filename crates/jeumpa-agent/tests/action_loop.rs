//! Kontrak loop pemilih tindakan: pilih, jalankan, catat, lanjutkan.

use jeumpa_agent::{Action, ActionLoop, Agent, Policy};

struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "jeumpa-action-loop-test-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join("root/docs")).unwrap();
        Self(path)
    }

    fn root(&self) -> std::path::PathBuf {
        self.0.join("root")
    }

    fn read(&self, relative: &str) -> Option<String> {
        std::fs::read_to_string(self.root().join(relative)).ok()
    }

    fn write(&self, relative: &str, text: &str) {
        std::fs::write(self.root().join(relative), text).unwrap();
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn policy(max_steps: usize) -> Policy {
    Policy::new("policy-agent", vec![String::from("docs")]).with_max_steps(max_steps)
}

fn plan(path: &str, content: &str) -> String {
    let content = content.replace('\\', "\\\\").replace('\n', "\\n");
    format!(r#"{{"operations":[{{"op":"write","path":"{path}","content":"{content}"}}]}}"#)
}

#[test]
fn approves_applies_and_stops_within_policy() {
    let scratch = Scratch::new("approve");
    scratch.write("docs/notes.md", "alpha\n");
    let plans = vec![plan("docs/notes.md", "alpha\nbeta\n")];

    let mut runner = ActionLoop::open(scratch.root(), plans, policy(8)).unwrap();
    let actions = runner.run().unwrap();

    assert_eq!(
        actions,
        [
            Action::Propose { index: 0 },
            Action::Review {
                txn: actions[1].txn().to_string(),
                approve: true,
                reason: String::from("within policy"),
            },
            Action::Apply {
                txn: actions[2].txn().to_string(),
            },
            Action::Stop {
                reason: String::from("no more plans"),
            },
        ]
    );
    assert_eq!(
        scratch.read("docs/notes.md").as_deref(),
        Some("alpha\nbeta\n")
    );
    assert_eq!(runner.steps(), 3);

    // Pilihan tercatat, dan rantai audit tetap utuh.
    let records = runner.agent().records();
    assert_eq!(
        records
            .iter()
            .filter(|record| record.action == "select")
            .count(),
        3
    );
    assert!(records
        .iter()
        .all(|record| record.action != "select" || !record.detail.is_empty()));
    assert_eq!(runner.agent().verify_audit().unwrap(), records.len());
}

#[test]
fn rejects_a_path_outside_the_policy_and_leaves_files_alone() {
    let scratch = Scratch::new("reject");
    let plans = vec![plan("secrets/keys.md", "leak\n")];

    let mut runner = ActionLoop::open(scratch.root(), plans, policy(8)).unwrap();
    let actions = runner.run().unwrap();

    assert!(matches!(&actions[1], Action::Review { approve: false, .. }));
    assert_eq!(actions.len(), 3);
    assert_eq!(scratch.read("secrets/keys.md"), None);
    assert!(!scratch.root().join("secrets").exists());

    let review = runner
        .agent()
        .records()
        .iter()
        .find(|record| record.action == "review")
        .unwrap()
        .clone();
    assert!(review.detail.starts_with("reject reviewer=policy-agent"));
}

#[test]
fn continues_with_the_next_plan_after_a_rejection() {
    let scratch = Scratch::new("next");
    scratch.write("docs/a.md", "one\n");
    let plans = vec![
        plan("secrets/keys.md", "leak\n"),
        plan("docs/a.md", "two\n"),
    ];

    let mut runner = ActionLoop::open(scratch.root(), plans, policy(10)).unwrap();
    let actions = runner.run().unwrap();

    assert_eq!(actions.len(), 6);
    assert_eq!(scratch.read("docs/a.md").as_deref(), Some("two\n"));
    assert_eq!(scratch.read("secrets/keys.md"), None);

    let decisions: Vec<(&str, bool)> = actions
        .iter()
        .filter_map(|action| match action {
            Action::Review { approve, .. } => Some((action.txn(), *approve)),
            _ => None,
        })
        .collect();
    assert_eq!(decisions.len(), 2);
    assert!(!decisions[0].1);
    assert!(decisions[1].1);
}

#[test]
fn stops_at_the_step_budget_without_touching_files() {
    let scratch = Scratch::new("budget");
    scratch.write("docs/notes.md", "alpha\n");
    let plans = vec![plan("docs/notes.md", "alpha\nbeta\n")];

    let mut runner = ActionLoop::open(scratch.root(), plans, policy(1)).unwrap();
    let actions = runner.run().unwrap();

    assert_eq!(actions.len(), 2);
    assert!(matches!(&actions[1], Action::Stop { reason } if reason == "step budget reached"));
    assert_eq!(scratch.read("docs/notes.md").as_deref(), Some("alpha\n"));
    assert_eq!(runner.steps(), 1);
}

#[test]
fn resumes_from_the_audit_log_without_repeating_plans() {
    let scratch = Scratch::new("resume");
    scratch.write("docs/a.md", "one\n");
    scratch.write("docs/b.md", "one\n");
    let plans = vec![plan("docs/a.md", "two\n"), plan("docs/b.md", "two\n")];

    let mut first = ActionLoop::open(scratch.root(), plans.clone(), policy(2)).unwrap();
    let first_actions = first.run().unwrap();
    assert_eq!(first_actions.len(), 3);
    assert_eq!(scratch.read("docs/a.md").as_deref(), Some("one\n"));
    drop(first);

    let mut second = ActionLoop::open(scratch.root(), plans.clone(), policy(8)).unwrap();
    let second_actions = second.run().unwrap();

    // Apply yang tertunda lebih dulu, lalu rencana kedua; rencana pertama
    // tidak diusulkan ulang walaupun daftar rencana diberikan lagi.
    assert!(matches!(&second_actions[0], Action::Apply { .. }));
    assert_eq!(
        second_actions
            .iter()
            .filter(|action| matches!(action, Action::Propose { index: 0 }))
            .count(),
        0
    );
    assert_eq!(scratch.read("docs/a.md").as_deref(), Some("two\n"));
    assert_eq!(scratch.read("docs/b.md").as_deref(), Some("two\n"));

    let mut third = ActionLoop::open(scratch.root(), plans, policy(8)).unwrap();
    let third_actions = third.run().unwrap();
    assert_eq!(
        third_actions,
        [Action::Stop {
            reason: String::from("no more plans"),
        }]
    );
    assert_eq!(third.steps(), 0);
}

#[test]
fn rejects_a_change_above_the_byte_limit() {
    let scratch = Scratch::new("bytes");
    scratch.write("docs/big.md", "old\n");
    let plans = vec![plan("docs/big.md", "0123456789\n")];

    let mut runner =
        ActionLoop::open(scratch.root(), plans, policy(8).with_max_change_bytes(4)).unwrap();
    let actions = runner.run().unwrap();

    assert!(matches!(&actions[1], Action::Review { approve: false, .. }));
    assert_eq!(scratch.read("docs/big.md").as_deref(), Some("old\n"));
}

#[test]
fn loop_needs_a_reviewer_and_a_step_budget() {
    let scratch = Scratch::new("config");
    let plans = vec![plan("docs/a.md", "x\n")];

    let mut empty = policy(4);
    empty.reviewer = String::from("   ");
    assert!(ActionLoop::open(scratch.root(), plans.clone(), empty).is_err());
    assert!(ActionLoop::open(scratch.root(), plans, policy(0)).is_err());

    // Audit log tetap kosong: tidak ada langkah yang dicatat sebelum aturan sah.
    let agent = Agent::open(scratch.root()).unwrap();
    assert!(agent.records().is_empty());
}
