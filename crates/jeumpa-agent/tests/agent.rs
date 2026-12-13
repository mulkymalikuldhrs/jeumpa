//! Kontrak alur Gate 7: usul → review → terapkan.

use jeumpa_agent::{parse_plan, Agent, AgentError, Operation};

struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("jeumpa-agent-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join("root/docs")).unwrap();
        Self(path)
    }

    fn root(&self) -> std::path::PathBuf {
        self.0.join("root")
    }

    fn read(&self, relative: &str) -> String {
        std::fs::read_to_string(self.root().join(relative)).unwrap()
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

const WRITE_PLAN: &str =
    r#"{"operations":[{"op":"write","path":"docs/notes.md","content":"alpha\ngamma\n"}]}"#;

#[test]
fn plan_never_touches_files_and_emits_a_diff() {
    let scratch = Scratch::new("plan");
    scratch.write("docs/notes.md", "alpha\nbeta\n");
    let mut agent = Agent::open(scratch.root()).unwrap();

    let proposal = agent.propose(WRITE_PLAN).unwrap();

    assert_eq!(scratch.read("docs/notes.md"), "alpha\nbeta\n");
    assert_eq!(proposal.changes.len(), 1);
    assert_eq!(proposal.changes[0].path, "docs/notes.md");
    assert!(proposal.diff.contains("--- a/docs/notes.md\n"));
    assert!(proposal.diff.contains("-beta\n"));
    assert!(proposal.diff.contains("+gamma\n"));
    assert!(proposal.diff_path.exists());
    assert_eq!(
        std::fs::read_to_string(&proposal.diff_path).unwrap(),
        proposal.diff
    );
    assert_eq!(proposal.diff_sha256.len(), 64);

    let records = agent.records();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].action, "plan");
    assert_eq!(records[0].txn, proposal.txn);
    assert_eq!(agent.verify_audit().unwrap(), 1);
}

#[test]
fn apply_needs_an_approved_review_and_runs_once() {
    let scratch = Scratch::new("apply");
    scratch.write("docs/notes.md", "alpha\nbeta\n");
    let mut agent = Agent::open(scratch.root()).unwrap();
    let proposal = agent.propose(WRITE_PLAN).unwrap();

    let refused = agent.apply(&proposal.txn).unwrap_err();
    assert!(matches!(refused, AgentError::State(_)));
    assert_eq!(scratch.read("docs/notes.md"), "alpha\nbeta\n");

    agent.review(&proposal.txn, true, "owner").unwrap();
    assert_eq!(agent.apply(&proposal.txn).unwrap(), 1);
    assert_eq!(scratch.read("docs/notes.md"), "alpha\ngamma\n");

    let twice = agent.apply(&proposal.txn).unwrap_err();
    assert!(matches!(twice, AgentError::State(_)));

    let actions: Vec<&str> = agent
        .records()
        .iter()
        .map(|record| record.action.as_str())
        .collect();
    assert_eq!(actions, ["plan", "review", "apply"]);
    assert_eq!(agent.verify_audit().unwrap(), 3);
}

#[test]
fn a_rejected_plan_is_never_applied() {
    let scratch = Scratch::new("reject");
    scratch.write("docs/notes.md", "alpha\nbeta\n");
    let mut agent = Agent::open(scratch.root()).unwrap();
    let proposal = agent.propose(WRITE_PLAN).unwrap();

    agent.review(&proposal.txn, false, "owner").unwrap();
    assert!(agent.apply(&proposal.txn).is_err());
    assert_eq!(scratch.read("docs/notes.md"), "alpha\nbeta\n");
}

#[test]
fn a_changed_file_makes_the_plan_stale() {
    let scratch = Scratch::new("stale");
    scratch.write("docs/notes.md", "alpha\nbeta\n");
    let mut agent = Agent::open(scratch.root()).unwrap();
    let proposal = agent.propose(WRITE_PLAN).unwrap();

    scratch.write("docs/notes.md", "changed elsewhere\n");
    agent.review(&proposal.txn, true, "owner").unwrap();
    let refused = agent.apply(&proposal.txn).unwrap_err();
    assert!(matches!(refused, AgentError::State(_)));
    assert_eq!(scratch.read("docs/notes.md"), "changed elsewhere\n");
}

#[test]
fn delete_works_and_new_files_appear_in_the_diff() {
    let scratch = Scratch::new("delete");
    scratch.write("docs/old.md", "gone\n");
    let mut agent = Agent::open(scratch.root()).unwrap();
    let plan = r#"{"operations":[{"op":"delete","path":"docs/old.md"},{"op":"write","path":"docs/new.md","content":"fresh\n"}]}"#;
    let proposal = agent.propose(plan).unwrap();
    assert_eq!(proposal.changes.len(), 2);
    assert!(proposal.diff.contains("--- a/docs/old.md\n"));
    assert!(proposal.diff.contains("--- a/docs/new.md\n"));
    assert!(proposal.diff.contains("@@ -0,0 +1,1 @@\n"));

    agent.review(&proposal.txn, true, "owner").unwrap();
    assert_eq!(agent.apply(&proposal.txn).unwrap(), 2);
    assert!(!scratch.root().join("docs/old.md").exists());
    assert_eq!(scratch.read("docs/new.md"), "fresh\n");
}

#[test]
fn identical_content_is_not_a_change() {
    let scratch = Scratch::new("noop");
    scratch.write("docs/notes.md", "same\n");
    let mut agent = Agent::open(scratch.root()).unwrap();
    let plan = r#"{"operations":[{"op":"write","path":"docs/notes.md","content":"same\n"}]}"#;
    let error = agent.propose(plan).unwrap_err();
    assert!(matches!(error, AgentError::Plan(_)));
    assert!(agent.records().is_empty());
}

#[test]
fn plan_rejects_escapes_and_unknown_ops() {
    let scratch = Scratch::new("escape");
    let mut agent = Agent::open(scratch.root()).unwrap();
    for plan in [
        r#"{"operations":[{"op":"write","path":"../outside.md","content":"x\n"}]}"#,
        r#"{"operations":[{"op":"write","path":"/tmp/outside.md","content":"x\n"}]}"#,
        r#"{"operations":[{"op":"write","path":".jeumpa/audit.jsonl","content":"x\n"}]}"#,
        r#"{"operations":[{"op":"delete","path":"../outside.md"}]}"#,
        r#"{"operations":[{"op":"chmod","path":"docs/a.md"}]}"#,
        r#"{"operations":[{"op":"write","path":"docs/a.md"}]}"#,
        r#"{"operations":[]}"#,
        r#"{"operations":[{"op":"write","path":"a.md","content":"1\n"},{"op":"write","path":"a.md","content":"2\n"}]}"#,
    ] {
        assert!(
            agent.propose(plan).is_err(),
            "plan should be refused: {plan}"
        );
    }
    assert!(agent.records().is_empty());
    assert!(!scratch.root().parent().unwrap().join("outside.md").exists());
}

#[cfg(unix)]
#[test]
fn symlink_escape_is_refused() {
    let scratch = Scratch::new("symlink");
    let outside = scratch.0.join("outside.md");
    std::fs::write(&outside, "keep\n").unwrap();
    std::os::unix::fs::symlink(&outside, scratch.root().join("docs/link.md")).unwrap();

    let mut agent = Agent::open(scratch.root()).unwrap();
    let plan = r#"{"operations":[{"op":"write","path":"docs/link.md","content":"hacked\n"}]}"#;
    assert!(agent.propose(plan).is_err());
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "keep\n");
}

#[test]
fn edited_audit_log_fails_to_reopen() {
    let scratch = Scratch::new("audit");
    scratch.write("docs/a.md", "one\n");
    scratch.write("docs/b.md", "two\n");
    let mut agent = Agent::open(scratch.root()).unwrap();
    let first = agent
        .propose(r#"{"operations":[{"op":"write","path":"docs/a.md","content":"ONE\n"}]}"#)
        .unwrap();
    agent
        .propose(r#"{"operations":[{"op":"write","path":"docs/b.md","content":"TWO\n"}]}"#)
        .unwrap();
    assert_eq!(agent.verify_audit().unwrap(), 2);
    drop(agent);

    let path = scratch.root().join(".jeumpa/audit.jsonl");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("changes=1", "changes=7")).unwrap();
    assert!(Agent::open(scratch.root()).is_err());
    let _ = first;
}

#[test]
fn parse_plan_reads_both_operations() {
    let plan = parse_plan(
        r#"{"operations":[{"op":"write","path":"docs/a.md","content":"hi\n"},{"op":"delete","path":"docs/b.md"}]}"#,
    )
    .unwrap();
    assert_eq!(plan.operations.len(), 2);
    assert_eq!(plan.operations[0].path(), "docs/a.md");
    assert!(matches!(
        &plan.operations[0],
        Operation::Write { content, .. } if content == "hi\n"
    ));
    assert!(matches!(&plan.operations[1], Operation::Delete { .. }));
}
