//! Unit tests for `reviewed_heads` (#5280).

use std::collections::BTreeSet;

use crate::reviewed_heads::{count_pr, format_counts, issue_had_p1_at, ReadyPr, ReviewRecord};

const HEAD: &str = "abcdef1234567890abcdef1234567890abcdef12";
const RULE_FROM: &str = "2026-12-01T12:00:00Z";

fn collabs() -> BTreeSet<String> {
    ["mkinney", "qsmits", "NeoTech"].into_iter().map(str::to_string).collect()
}

fn pr(body: &str, files: &[&str], records: Vec<ReviewRecord>) -> ReadyPr {
    ReadyPr {
        number: 9001,
        author: "paulsvc".into(),
        head: HEAD.into(),
        created_at: "2026-12-05T00:00:00Z".into(),
        body: body.into(),
        files: files.iter().map(|s| (*s).to_string()).collect(),
        records,
    }
}

fn good_body(agent: &str, level: &str) -> String {
    format!(
        "<!-- pr-reviewer: {HEAD} -->\nAgent: {agent} · mkinney\nLevel: {level}\nReady to merge\n\n| Command | Outcome |\n|---|---|\n| `cargo test` | ok |"
    )
}

#[test]
fn marker_without_agent_counts_only_before_rule_from() {
    let legacy_before = ReviewRecord {
        author: "mkinney".into(),
        editor: None,
        last_edited_at: None,
        timestamp: "2026-11-30T10:00:00Z".into(),
        body: format!("<!-- pr-reviewer: {HEAD} -->\nReady to merge"),
    };
    let legacy_after = ReviewRecord {
        author: "qsmits".into(),
        editor: None,
        last_edited_at: None,
        timestamp: "2026-12-02T10:00:00Z".into(),
        body: format!("<!-- pr-reviewer: {HEAD} -->\nReady to merge"),
    };
    let p = pr("Agent: worker-1 · paulsvc\nFixes #100", &["crates/app/src/lib.rs"], vec![legacy_before, legacy_after]);
    let c = count_pr(&p, &collabs(), RULE_FROM, &BTreeSet::new());
    assert_eq!(c.have, 1);
    assert_eq!(c.need, 1);
    assert_eq!(c.agents, vec!["old:mkinney"]);
}

#[test]
fn author_own_agent_id_is_ignored() {
    let same_agent = ReviewRecord {
        author: "mkinney".into(),
        editor: None,
        last_edited_at: None,
        timestamp: "2026-12-05T01:00:00Z".into(),
        body: good_body("worker-1", "normal"),
    };
    let p = pr("Agent: worker-1 · paulsvc\nFixes #100", &["crates/app/src/lib.rs"], vec![same_agent]);
    let c = count_pr(&p, &collabs(), RULE_FROM, &BTreeSet::new());
    assert_eq!(c.have, 0);
    assert_eq!(c.need, 1);
}

#[test]
fn p1_pr_with_one_review_needs_two_including_when_p1_was_removed_after_open() {
    let rev = ReviewRecord {
        author: "mkinney".into(),
        editor: None,
        last_edited_at: None,
        timestamp: "2026-12-05T01:00:00Z".into(),
        body: good_body("rev-1", "safety floor"),
    };
    let p = pr("Agent: worker-1 · paulsvc\nFixes #100", &["crates/app/src/lib.rs"], vec![rev]);
    let mut p1 = BTreeSet::new();
    assert!(issue_had_p1_at(
        &[
            ("labeled".into(), "P1".into(), "2026-12-04T00:00:00Z".into()),
            ("unlabeled".into(), "P1".into(), "2026-12-06T00:00:00Z".into()),
        ],
        &p.created_at
    ));
    p1.insert(100);
    let c = count_pr(&p, &collabs(), RULE_FROM, &p1);
    assert_eq!(c.have, 1);
    assert_eq!(c.need, 2);
    assert_eq!(format_counts(&[c]).trim(), format!("9001 paulsvc {HEAD} 1/2 rev-1"));
}

#[test]
fn record_edited_by_different_account_is_ignored() {
    let edited = ReviewRecord {
        author: "mkinney".into(),
        editor: Some("paulsvc".into()),
        last_edited_at: Some("2026-12-05T02:00:00Z".into()),
        timestamp: "2026-12-05T01:00:00Z".into(),
        body: good_body("rev-1", "normal"),
    };
    let p = pr("Agent: worker-1 · paulsvc\nFixes #100", &["crates/app/src/lib.rs"], vec![edited]);
    let c = count_pr(&p, &collabs(), RULE_FROM, &BTreeSet::new());
    assert_eq!(c.have, 0);
    assert_eq!(c.need, 1);
}

#[test]
fn missing_evidence_rows_or_not_built_is_ignored() {
    let no_table = ReviewRecord {
        author: "mkinney".into(),
        editor: None,
        last_edited_at: None,
        timestamp: "2026-12-05T01:00:00Z".into(),
        body: format!("<!-- pr-reviewer: {HEAD} -->\nAgent: rev-1 · mkinney\nLevel: normal\nReady to merge"),
    };
    let p = pr("Agent: worker-1 · paulsvc\nFixes #100", &["crates/app/src/lib.rs"], vec![no_table]);
    let c = count_pr(&p, &collabs(), RULE_FROM, &BTreeSet::new());
    assert_eq!(c.have, 0);
}
