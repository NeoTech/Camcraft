//! Counted-review scanner for `cargo xtask merge-plan --reviewed-heads` (#5280).
//! Evaluates collaborator status, `Agent:` id vs PR author, `RULE_FROM` (PR #5253
//! merge timestamp) for legacy reviews without `Agent:`, `Level:` and evidence
//! table rows, GraphQL `editor` / `lastEditedAt`, and current or open-time `P1`.
//! Provenance: our own review process tooling (`AGENTS.md` Review tier / Only
//! collaborators' reviews count / Each record names its agent).

use std::collections::{BTreeMap, BTreeSet};

use regex::Regex;

/// One review or PR comment record fetched for a PR head.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewRecord {
    pub author: String,
    pub editor: Option<String>,
    pub last_edited_at: Option<String>,
    pub timestamp: String,
    pub body: String,
}

/// One open, non-draft PR to evaluate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadyPr {
    pub number: u32,
    pub author: String,
    pub head: String,
    pub created_at: String,
    pub body: String,
    pub files: Vec<String>,
    pub records: Vec<ReviewRecord>,
}

/// Result of counting valid reviews on `pr`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadCount {
    pub number: u32,
    pub author: String,
    pub head: String,
    pub have: usize,
    pub need: usize,
    pub agents: Vec<String>,
}

/// Extract `Agent: <id>` (first `Agent:` line, trimmed before `·` or EOL).
pub fn extract_agent(text: &str) -> Option<String> {
    let re = Regex::new(r"(?m)^Agent:\s*([^·\r\n]*[^ ·\r\n])").ok()?;
    re.captures(text)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Extract linked issue numbers from `Fixes #N` / `Refs #N` in `body`.
pub fn linked_issues(body: &str) -> Vec<u32> {
    let Ok(re) = Regex::new(r"(?:Fixes|Refs)\s+#([0-9]+)") else {
        return Vec::new();
    };
    let mut out: Vec<u32> = re
        .captures_iter(body)
        .filter_map(|c| c.get(1)?.as_str().parse().ok())
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// True when the PR touches safety-floor paths (`AGENTS.md` A safety PR is read from the diff).
pub fn is_safety_pr(files: &[String]) -> bool {
    files.iter().any(|p| {
        p.starts_with("assets/posts/")
            || ["motion", "pathkernel", "sim", "post", "gcode", "cl"]
                .iter()
                .any(|k| p.starts_with(&format!("crates/{k}/")))
    })
}

fn extract_level(body: &str) -> Option<&str> {
    for line in body.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("Level:") {
            let v = rest.trim();
            if v == "normal" || v == "safety floor" {
                return Some(v);
            }
        }
    }
    None
}

fn has_evidence_table(body: &str) -> bool {
    let mut saw_sep = false;
    for line in body.lines() {
        let t = line.trim();
        if !t.starts_with('|') {
            continue;
        }
        if t.contains("---") {
            saw_sep = true;
            continue;
        }
        if saw_sep {
            return true;
        }
    }
    false
}

fn marker_prefix(head: &str) -> String {
    format!("<!-- pr-reviewer: {head} -->")
}

/// Count valid reviews for `pr` given collaborators, `RULE_FROM`, and the set of
/// linked issues that are `P1` now or were `P1` when `pr` opened.
pub fn count_pr(
    pr: &ReadyPr,
    collaborators: &BTreeSet<String>,
    rule_from: &str,
    p1_issues: &BTreeSet<u32>,
) -> HeadCount {
    let issues = linked_issues(&pr.body);
    let is_p1 = issues.iter().any(|n| p1_issues.contains(n));
    let need_safety = is_p1 || is_safety_pr(&pr.files);
    let need = if is_p1 { 2 } else { 1 };
    let pr_agent = extract_agent(&pr.body);
    let marker = marker_prefix(&pr.head);
    let mut counted: BTreeSet<String> = BTreeSet::new();

    for rec in &pr.records {
        if !collaborators.contains(&rec.author) {
            continue;
        }
        if !rec.body.starts_with(&marker) {
            continue;
        }
        if let Some(editor) = &rec.editor
            && !editor.is_empty()
            && editor != &rec.author
        {
            continue;
        }
        let _ = &rec.last_edited_at;
        let Some(agent) = extract_agent(&rec.body) else {
            if !rec.timestamp.is_empty() && rec.timestamp.as_str() < rule_from {
                counted.insert(format!("old:{}", rec.author));
            }
            continue;
        };
        if pr_agent.as_deref() == Some(agent.as_str()) {
            continue;
        }
        if rec.body.contains("Not built") && !has_evidence_table(&rec.body) {
            continue;
        }
        let Some(level) = extract_level(&rec.body) else {
            continue;
        };
        if need_safety && level != "safety floor" {
            continue;
        }
        if !has_evidence_table(&rec.body) {
            continue;
        }
        counted.insert(agent);
    }

    let agents: Vec<String> = counted.into_iter().collect();
    HeadCount {
        number: pr.number,
        author: pr.author.clone(),
        head: pr.head.clone(),
        have: agents.len(),
        need,
        agents,
    }
}

/// Format counted heads as `<number> <author> <head> <have>/<need> <agents_csv>`.
pub fn format_counts(counts: &[HeadCount]) -> String {
    let mut out = String::new();
    for c in counts {
        let agents = if c.agents.is_empty() { "-".to_string() } else { c.agents.join(",") };
        out.push_str(&format!("{} {} {} {}/{} {}\n", c.number, c.author, c.head, c.have, c.need, agents));
    }
    out
}

/// Determine whether an issue had `P1` at `pr_created_at` from `labeled`/`unlabeled`
/// `(event, label, created_at)` timeline rows (ordered chronologically).
pub fn issue_had_p1_at(events: &[(String, String, String)], pr_created_at: &str) -> bool {
    let mut active = false;
    for (ev, label, at) in events {
        if at.as_str() > pr_created_at {
            break;
        }
        if label == "P1" {
            if ev == "labeled" {
                active = true;
            } else if ev == "unlabeled" {
                active = false;
            }
        }
    }
    active
}

/// Query GitHub via `gh` and print reviewed-head counts for all ready PRs (or `filter_pr`).
pub fn run(repo: Option<&str>, filter_pr: Option<u32>, mut gh: impl FnMut(&[&str]) -> Result<String, String>) -> Result<String, String> {
    let repo = match repo {
        Some(r) => r.to_string(),
        None => gh(&["repo", "view", "--json", "nameWithOwner", "--jq", ".nameWithOwner"])?.trim().to_string(),
    };
    let (owner, name) = repo.split_once('/').ok_or_else(|| format!("bad repo '{repo}'"))?;
    let collabs_raw = gh(&["api", &format!("repos/{repo}/collaborators"), "--paginate", "--jq", ".[] | select(.permissions.push) | .login"])?;
    let collaborators: BTreeSet<String> = collabs_raw.lines().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect();
    let rule_from = gh(&["pr", "view", "5253", "--repo", &repo, "--json", "mergedAt", "--jq", ".mergedAt // \"9999\""])?.trim().to_string();
    let p1_raw = gh(&["issue", "list", "--repo", &repo, "--label", "P1", "--state", "all", "--limit", "200", "--json", "number", "--jq", ".[].number"])?;
    let mut p1_open_or_closed: BTreeSet<u32> = p1_raw.lines().filter_map(|s| s.trim().parse().ok()).collect();

    let pr_numbers: Vec<u32> = if let Some(n) = filter_pr {
        vec![n]
    } else {
        let list = gh(&["pr", "list", "--repo", &repo, "--state", "open", "--limit", "100", "--json", "number,isDraft", "--jq", ".[] | select(.isDraft|not) | .number"])?;
        list.lines().filter_map(|s| s.trim().parse().ok()).collect()
    };

    let mut prs = Vec::new();
    let mut timeline_cache: BTreeMap<u32, Vec<(String, String, String)>> = BTreeMap::new();
    let query = "query($owner:String!, $name:String!, $number:Int!) { repository(owner:$owner, name:$name) { pullRequest(number:$number) { number isDraft state createdAt headRefOid body author { login } files(first:100) { nodes { path } } reviews(first:100) { nodes { author { login } editor { login } lastEditedAt submittedAt body } } comments(first:100) { nodes { author { login } editor { login } lastEditedAt createdAt body } } } } }";
    let jq_pr = ".data.repository.pullRequest | select(.isDraft|not) | select(.state==\"OPEN\") | [\"PR\", (.number|tostring), (.author.login // \"\"), .headRefOid, .createdAt, (.files.nodes|map(.path)|join(\"\\u001f\")), (.body|@base64)] | @tsv";
    let jq_recs = ".data.repository.pullRequest | ((.reviews.nodes[] | [\"REC\", (.author.login // \"\"), (.editor.login // \"\"), (.lastEditedAt // \"\"), (.submittedAt // \"\"), (.body|@base64)]), (.comments.nodes[] | [\"REC\", (.author.login // \"\"), (.editor.login // \"\"), (.lastEditedAt // \"\"), (.createdAt // \"\"), (.body|@base64)])) | @tsv";

    for num in pr_numbers {
        let num_s = num.to_string();
        let pr_row = gh(&["api", "graphql", "-f", &format!("query={query}"), "-F", &format!("owner={owner}"), "-F", &format!("name={name}"), "-F", &format!("number={num_s}"), "--jq", jq_pr])?;
        let line = pr_row.trim();
        if line.is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let [_, _, author, head, created_at, files_raw, body_b64] = cols.as_slice() else {
            return Err(format!("bad graphql PR row for #{num}"));
        };
        let rec_rows = gh(&["api", "graphql", "-f", &format!("query={query}"), "-F", &format!("owner={owner}"), "-F", &format!("name={name}"), "-F", &format!("number={num_s}"), "--jq", jq_recs])?;
        let mut records = Vec::new();
        for rline in rec_rows.lines().filter(|l| !l.trim().is_empty()) {
            let rcols: Vec<&str> = rline.split('\t').collect();
            let [_, rauthor, reditor, redited, rts, rbody_b64] = rcols.as_slice() else {
                continue;
            };
            records.push(ReviewRecord {
                author: (*rauthor).to_string(),
                editor: (!reditor.is_empty()).then(|| (*reditor).to_string()),
                last_edited_at: (!redited.is_empty()).then(|| (*redited).to_string()),
                timestamp: (*rts).to_string(),
                body: decode_b64(rbody_b64)?,
            });
        }
        let body = decode_b64(body_b64)?;
        for iss in linked_issues(&body) {
            if !p1_open_or_closed.contains(&iss) {
                let evs = match timeline_cache.get(&iss) {
                    Some(v) => v,
                    None => {
                        let raw = gh(&["api", &format!("repos/{repo}/issues/{iss}/events"), "--paginate", "--jq", ".[] | select(.event==\"labeled\" or .event==\"unlabeled\") | [.event, .label.name, .created_at] | @tsv"])?;
                        let parsed = raw.lines().filter_map(|l| {
                            let mut it = l.split('\t');
                            Some((it.next()?.to_string(), it.next()?.to_string(), it.next()?.to_string()))
                        }).collect();
                        timeline_cache.entry(iss).or_insert(parsed)
                    }
                };
                if issue_had_p1_at(evs, created_at) {
                    p1_open_or_closed.insert(iss);
                }
            }
        }
        prs.push(ReadyPr {
            number: num,
            author: (*author).to_string(),
            head: (*head).to_string(),
            created_at: (*created_at).to_string(),
            body,
            files: files_raw.split('\u{001f}').filter(|s| !s.is_empty()).map(str::to_string).collect(),
            records,
        });
    }

    let counts: Vec<HeadCount> = prs.iter().map(|pr| count_pr(pr, &collaborators, &rule_from, &p1_open_or_closed)).collect();
    Ok(format_counts(&counts))
}

fn decode_b64(s: &str) -> Result<String, String> {
    let clean: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    let val = |b: u8| -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    for chunk in clean.chunks(4) {
        if chunk.len() < 4 {
            return Err("invalid base64 length".into());
        }
        let a = val(chunk[0]).ok_or("invalid base64 byte")?;
        let b = val(chunk[1]).ok_or("invalid base64 byte")?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2]).ok_or("invalid base64 byte")?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3]).ok_or("invalid base64 byte")?;
                out.push((c << 6) | d);
            }
        }
    }
    String::from_utf8(out).map_err(|e| format!("base64 utf8: {e}"))
}
