//! jeumpa-agent — CLI kerangka Gate 7.
//!
//! ```text
//! jeumpa-agent plan   --root <dir> --plan <file> [--out <file>]
//! jeumpa-agent review --root <dir> --txn <id> --approve|--reject --reviewer <name>
//! jeumpa-agent apply  --root <dir> --txn <id>
//! jeumpa-agent audit  --root <dir>
//! jeumpa-agent loop   --root <dir> --plan <file>... --allow <prefix>...
//!                     --reviewer <name> [--max-steps <n>] [--max-bytes <n>]
//! ```
//!
//! `plan` tidak menyentuh berkas kerja. `apply` menolak jalan tanpa review
//! `approve`. Semua langkah masuk ke `.jeumpa/audit.jsonl`.
//!
//! Kode keluar: 0 berhasil, 2 kesalahan pemakaian atau penolakan sandbox.

use jeumpa_agent::{Action, ActionLoop, Agent, AgentError, Policy, Proposal};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
jeumpa-agent — sandboxed changes as diffs, with an audit log

Usage:
  jeumpa-agent plan   --root <dir> --plan <file> [--out <diff-file>]
  jeumpa-agent review --root <dir> --txn <id> --approve|--reject --reviewer <name>
  jeumpa-agent apply  --root <dir> --txn <id>
  jeumpa-agent audit  --root <dir>
  jeumpa-agent loop   --root <dir> --plan <file>... --allow <prefix>...
                      --reviewer <name> [--max-steps <n>] [--max-bytes <n>]
  jeumpa-agent --version
  jeumpa-agent --help

plan: reads a JSON plan ({\"operations\": [...]}) and writes a unified diff
to <root>/.jeumpa/diffs/<txn>.diff. It does not change any working file.
Paths are relative to <root>; absolute paths, `..`, `.jeumpa/`, and symlinks
that leave <root> are rejected. Files must be UTF-8 text and at most
256 KiB.

review: records one human decision per transaction. apply refuses to run
without an approved review, and refuses again if a file changed since the
plan was made. Every step appends to <root>/.jeumpa/audit.jsonl, a
SHA-256 hash chain; an edited line makes the log fail to reopen.

audit: re-reads the log from disk and prints its length and head hash.

loop: runs a rule-based action selector over the audit log. Each step it
chooses one action: propose the next plan, approve or reject the open
transaction against an allow list, apply an approved transaction, or stop.
The choice is appended as a `select` record, and the loop resumes from the
log, so a stopped run does not propose a plan twice. Approval comes from
the rule, not a human; `--reviewer` is the recorded name. Paths outside
`--allow` and changes above `--max-bytes` are rejected and never touch a
working file.

Exit codes: 0 success, 2 usage error, sandbox refusal, or wrong order.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("plan") => run(plan(&args[1..])),
        Some("review") => run(review(&args[1..])),
        Some("apply") => run(apply(&args[1..])),
        Some("audit") => run(audit(&args[1..])),
        Some("loop") => run(loop_(&args[1..])),
        Some("--version" | "-V") => {
            println!("jeumpa-agent {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("--help" | "-h") | None => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("jeumpa-agent: command `{other}` tidak dikenal\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn run(result: Result<(), AgentError>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("jeumpa-agent: {error}");
            ExitCode::from(2)
        }
    }
}

fn plan(args: &[String]) -> Result<(), AgentError> {
    let mut root: Option<PathBuf> = None;
    let mut plan_file: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                root = Some(PathBuf::from(value(args, index, "--root")?));
                index += 2;
            }
            "--plan" => {
                plan_file = Some(PathBuf::from(value(args, index, "--plan")?));
                index += 2;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, index, "--out")?));
                index += 2;
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => {
                return Err(AgentError::Plan(format!(
                    "opsi `{other}` tidak dikenal untuk plan"
                )));
            }
        }
    }
    let root = root.ok_or_else(|| AgentError::Plan(String::from("--root wajib")))?;
    let plan_file = plan_file.ok_or_else(|| AgentError::Plan(String::from("--plan wajib")))?;
    let text = std::fs::read_to_string(&plan_file).map_err(|error| {
        AgentError::Io(format!(
            "`{}` tidak bisa dibaca: {error}",
            plan_file.display()
        ))
    })?;

    let mut agent = Agent::open(&root)?;
    let proposal = agent.propose(&text)?;
    if let Some(out) = &out {
        if let Some(parent) = out.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|error| {
                AgentError::Io(format!("`{}` tidak bisa dibuat: {error}", parent.display()))
            })?;
        }
        std::fs::write(out, &proposal.diff).map_err(|error| {
            AgentError::Io(format!("`{}` tidak bisa ditulis: {error}", out.display()))
        })?;
    }
    println!("{}", summary(&proposal, out.as_deref()));
    Ok(())
}

fn review(args: &[String]) -> Result<(), AgentError> {
    let mut root: Option<PathBuf> = None;
    let mut txn: Option<String> = None;
    let mut reviewer: Option<String> = None;
    let mut approve: Option<bool> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                root = Some(PathBuf::from(value(args, index, "--root")?));
                index += 2;
            }
            "--txn" => {
                txn = Some(value(args, index, "--txn")?.to_string());
                index += 2;
            }
            "--reviewer" => {
                reviewer = Some(value(args, index, "--reviewer")?.to_string());
                index += 2;
            }
            "--approve" => {
                approve = Some(true);
                index += 1;
            }
            "--reject" => {
                approve = Some(false);
                index += 1;
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => {
                return Err(AgentError::Plan(format!(
                    "opsi `{other}` tidak dikenal untuk review"
                )));
            }
        }
    }
    let root = root.ok_or_else(|| AgentError::Plan(String::from("--root wajib")))?;
    let txn = txn.ok_or_else(|| AgentError::Plan(String::from("--txn wajib")))?;
    let reviewer = reviewer.ok_or_else(|| AgentError::Plan(String::from("--reviewer wajib")))?;
    let approve = approve
        .ok_or_else(|| AgentError::Plan(String::from("review butuh --approve atau --reject")))?;

    let mut agent = Agent::open(&root)?;
    agent.review(&txn, approve, &reviewer)?;
    println!(
        "{{\"status\":\"reviewed\",\"txn\":{},\"decision\":{},\"reviewer\":{}}}",
        quote(&txn),
        quote(if approve { "approve" } else { "reject" }),
        quote(reviewer.trim())
    );
    Ok(())
}

fn apply(args: &[String]) -> Result<(), AgentError> {
    let mut root: Option<PathBuf> = None;
    let mut txn: Option<String> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                root = Some(PathBuf::from(value(args, index, "--root")?));
                index += 2;
            }
            "--txn" => {
                txn = Some(value(args, index, "--txn")?.to_string());
                index += 2;
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => {
                return Err(AgentError::Plan(format!(
                    "opsi `{other}` tidak dikenal untuk apply"
                )));
            }
        }
    }
    let root = root.ok_or_else(|| AgentError::Plan(String::from("--root wajib")))?;
    let txn = txn.ok_or_else(|| AgentError::Plan(String::from("--txn wajib")))?;

    let mut agent = Agent::open(&root)?;
    let files = agent.apply(&txn)?;
    println!(
        "{{\"status\":\"applied\",\"txn\":{},\"files\":{files}}}",
        quote(&txn)
    );
    Ok(())
}

fn audit(args: &[String]) -> Result<(), AgentError> {
    let mut root: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                root = Some(PathBuf::from(value(args, index, "--root")?));
                index += 2;
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => {
                return Err(AgentError::Plan(format!(
                    "opsi `{other}` tidak dikenal untuk audit"
                )));
            }
        }
    }
    let root = root.ok_or_else(|| AgentError::Plan(String::from("--root wajib")))?;
    let agent = Agent::open(&root)?;
    let records = agent.verify_audit()?;
    let head = agent
        .records()
        .last()
        .map(|record| record.hash.as_str())
        .unwrap_or(jeumpa_agent::audit::GENESIS);
    println!(
        "{{\"status\":\"ok\",\"records\":{records},\"verified\":true,\"head\":{}}}",
        quote(head)
    );
    Ok(())
}

fn loop_(args: &[String]) -> Result<(), AgentError> {
    let mut root: Option<PathBuf> = None;
    let mut plans: Vec<String> = Vec::new();
    let mut allow: Vec<String> = Vec::new();
    let mut reviewer: Option<String> = None;
    let mut max_steps: Option<usize> = None;
    let mut max_bytes: Option<usize> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                root = Some(PathBuf::from(value(args, index, "--root")?));
                index += 2;
            }
            "--plan" => {
                let path = PathBuf::from(value(args, index, "--plan")?);
                let text = std::fs::read_to_string(&path).map_err(|error| {
                    AgentError::Io(format!("`{}` tidak bisa dibaca: {error}", path.display()))
                })?;
                plans.push(text);
                index += 2;
            }
            "--allow" => {
                allow.push(value(args, index, "--allow")?.to_string());
                index += 2;
            }
            "--reviewer" => {
                reviewer = Some(value(args, index, "--reviewer")?.to_string());
                index += 2;
            }
            "--max-steps" => {
                max_steps = Some(number(args, index, "--max-steps")?);
                index += 2;
            }
            "--max-bytes" => {
                max_bytes = Some(number(args, index, "--max-bytes")?);
                index += 2;
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => {
                return Err(AgentError::Plan(format!(
                    "opsi `{other}` tidak dikenal untuk loop"
                )));
            }
        }
    }
    let root = root.ok_or_else(|| AgentError::Plan(String::from("--root wajib")))?;
    let reviewer = reviewer.ok_or_else(|| AgentError::Plan(String::from("--reviewer wajib")))?;
    if plans.is_empty() {
        return Err(AgentError::Plan(String::from(
            "loop butuh sedikitnya satu --plan",
        )));
    }
    if allow.is_empty() {
        return Err(AgentError::Plan(String::from(
            "loop butuh sedikitnya satu --allow; daftar kosong akan menolak semua rencana",
        )));
    }
    let mut policy = Policy::new(reviewer, allow);
    if let Some(max_steps) = max_steps {
        policy = policy.with_max_steps(max_steps);
    }
    if let Some(max_bytes) = max_bytes {
        policy = policy.with_max_change_bytes(max_bytes);
    }

    let mut runner = ActionLoop::open(&root, plans, policy)?;
    let actions = runner.run()?;
    let mut proposed = 0;
    let mut approved = 0;
    let mut rejected = 0;
    let mut applied = 0;
    let mut stop = String::from("");
    for action in &actions {
        match action {
            Action::Propose { .. } => proposed += 1,
            Action::Review { approve, .. } => {
                if *approve {
                    approved += 1;
                } else {
                    rejected += 1;
                }
            }
            Action::Apply { .. } => applied += 1,
            Action::Stop { reason } => stop = reason.clone(),
        }
    }
    let records = runner.agent().records().len();
    let head = runner
        .agent()
        .records()
        .last()
        .map(|record| record.hash.as_str())
        .unwrap_or(jeumpa_agent::audit::GENESIS);
    println!(
        "{{\"status\":\"loop_done\",\"steps\":{},\"proposed\":{proposed},\"approved\":{approved},\"rejected\":{rejected},\"applied\":{applied},\"stop\":{},\"records\":{records},\"head\":{}}}",
        runner.steps(),
        quote(&stop),
        quote(head)
    );
    Ok(())
}

fn number(args: &[String], index: usize, flag: &str) -> Result<usize, AgentError> {
    let raw = value(args, index, flag)?;
    raw.parse::<usize>()
        .map_err(|_| AgentError::Plan(format!("{flag} butuh bilangan bulat tidak negatif")))
}

fn summary(proposal: &Proposal, out: Option<&Path>) -> String {
    let mut result = String::from("{\"status\":\"proposed\"");
    result.push_str(&format!(",\"txn\":{}", quote(&proposal.txn)));
    result.push_str(&format!(",\"changes\":{}", proposal.changes.len()));
    result.push_str(&format!(
        ",\"diff_sha256\":{}",
        quote(&proposal.diff_sha256)
    ));
    result.push_str(&format!(
        ",\"diff\":{}",
        quote(&proposal.diff_path.display().to_string())
    ));
    if let Some(out) = out {
        result.push_str(&format!(",\"out\":{}", quote(&out.display().to_string())));
    }
    result.push_str(",\"review\":\"required\"}");
    result
}

fn value<'a>(args: &'a [String], index: usize, flag: &str) -> Result<&'a str, AgentError> {
    args.get(index + 1)
        .map(String::as_str)
        .ok_or_else(|| AgentError::Plan(format!("{flag} butuh nilai")))
}

/// Kutipan JSON kecil untuk keluaran CLI.
fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}
