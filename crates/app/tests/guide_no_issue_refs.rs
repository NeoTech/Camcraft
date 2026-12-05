//! #5656: the user guide names no issue or pull request numbers. A reader at
//! the machine does not need the tracker number behind a behaviour, and a
//! closed issue reads as an open problem. Developer pages may keep them.
//! Provenance: our own docs convention; mirrors site/tests/test_guide_no_issue_refs.py.
//!
//! Gate map (#5656): covers site/content/guide/**/*.md.

use std::fs;
use std::path::{Path, PathBuf};

fn guide_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site/content/guide")
}

fn pages(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            pages(&p, out);
        } else if p.extension().is_some_and(|x| x == "md") {
            out.push(p);
        }
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The reference forms found on one prose line: `#796`, `issues/796`,
/// `pull/796`, `issue 796`, `PR #796`. A heading anchor such as `#3d-pocket`
/// has a letter after the digits, and a hex colour has `:`, `=` or `="`
/// before the `#`, so neither counts.
fn refs(line: &str) -> Vec<String> {
    let low = line.to_lowercase();
    let chars: Vec<char> = low.chars().collect();
    let mut found = Vec::new();
    for (i, &c) in chars.iter().enumerate() {
        let digits_after = |from: usize| chars[from..].iter().take_while(|d| d.is_ascii_digit()).count();
        if c == '#' {
            let n = digits_after(i + 1);
            let attr = i >= 2 && "\"'".contains(chars[i - 1]) && chars[i - 2] == '=';
            let before_ok = i == 0 || !(attr || is_word(chars[i - 1]) || "&:=/.-".contains(chars[i - 1]));
            let after_ok = chars.get(i + 1 + n).is_none_or(|a| !is_word(*a));
            if n > 0 && before_ok && after_ok {
                found.push(chars[i..i + 1 + n].iter().collect());
            }
        }
    }
    for key in ["issues/", "pull/", "issue ", "issues ", "pr ", "prs ", "pull request "] {
        let mut from = 0;
        while let Some(at) = low[from..].find(key) {
            let start = from + at;
            let ok_before = low[..start].chars().next_back().is_none_or(|p| !is_word(p));
            let rest = &low[start + key.len()..];
            let rest = rest.strip_prefix('#').unwrap_or(rest);
            if ok_before && rest.starts_with(|d: char| d.is_ascii_digit()) {
                found.push(low[start..start + key.len()].trim().to_string());
            }
            from = start + key.len();
        }
    }
    found
}

fn prose_refs(text: &str) -> Vec<(usize, String)> {
    let mut fenced = false;
    let mut out = Vec::new();
    for (n, line) in text.replace("\r\n", "\n").lines().enumerate() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if !fenced {
            out.extend(refs(line).into_iter().map(|r| (n + 1, r)));
        }
    }
    out
}

#[test]
fn the_reference_scanner_knows_references_from_anchors() {
    for hit in ["(#796)", "[#796](x)", "`#1902`", "issue 796", "Issue #5", "x/issues/796", "pull request #981", "\"#796\"", "PR 12"] {
        assert!(!prose_refs(hit).is_empty(), "missed: {hit}");
    }
    for miss in ["[3D Pocket](x.md#3d-pocket)", "(#2d-chamfer)", "color:#000", "style=\"#000\"", "```\n#5221 (see #796)\n```"] {
        assert!(prose_refs(miss).is_empty(), "false hit: {miss}");
    }
}

#[test]
fn the_user_guide_names_no_issue_numbers() {
    let mut files = Vec::new();
    pages(&guide_dir(), &mut files);
    assert!(files.len() > 20, "the guide pages were not found: {}", files.len());
    let mut found = Vec::new();
    for f in &files {
        let text = fs::read_to_string(f).unwrap_or_default();
        for (n, r) in prose_refs(&text) {
            found.push(format!("{}:{n}: {r}", f.strip_prefix(guide_dir()).unwrap_or(f).display()));
        }
    }
    assert!(found.is_empty(), "issue references in the user guide:\n{}", found.join("\n"));
}
