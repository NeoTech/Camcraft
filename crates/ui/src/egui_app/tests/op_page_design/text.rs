//! The design as lines of text, and the lines that differ.
//! Provenance: our own text form; the common lines are the textbook longest
//! common subsequence.

use std::collections::BTreeMap;

use egui::accesskit::Role;

use super::read::{Design, Item, is_input};

fn control(role: Role) -> &'static str {
    match role {
        Role::SpinButton => "number",
        Role::Slider => "slider",
        Role::ComboBox => "choice",
        Role::CheckBox | Role::Switch => "check",
        Role::RadioButton => "option",
        Role::TextInput | Role::MultilineTextInput => "text field",
        Role::Button => "button",
        Role::Link => "link",
        Role::Tab => "tab",
        Role::DisclosureTriangle => "section",
        _ => "text",
    }
}

/// `s` on one line, each number of it as `#`: a value is no design.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut in_number = false;
    for c in s.split_whitespace().collect::<Vec<_>>().join(" ").chars() {
        let part = c.is_ascii_digit() || (in_number && matches!(c, '.' | ','));
        if part && !in_number {
            out.push('#');
        }
        if !part {
            out.push(c);
        }
        in_number = part;
    }
    out
}

/// The value that most of `all` have; the smallest of them on a tie.
fn common(all: impl Iterator<Item = i64>) -> i64 {
    let mut n: BTreeMap<i64, usize> = BTreeMap::new();
    for v in all {
        *n.entry(v).or_default() += 1;
    }
    let most = n.values().copied().max().unwrap_or(0);
    n.into_iter().find(|(_, c)| *c == most).map_or(0, |(v, _)| v)
}

fn pt(v: f32) -> i64 {
    v.round() as i64
}

/// The places of the rows, in points from the left edge of the pane.
struct Columns {
    label: i64,
    control: i64,
    right: i64,
    height: i64,
    gap: i64,
    header: i64,
}

impl Columns {
    fn of(d: &Design) -> Self {
        let rows = || d.groups.iter().flat_map(|g| &g.items).filter(|i| is_input(i.role));
        let x = |v: f32| pt(v - d.pane.left());
        Columns {
            label: common(rows().filter_map(|i| i.caption).map(|c| x(c.left()))),
            control: common(rows().map(|i| x(i.rect.left()))),
            right: common(rows().map(|i| x(i.rect.right()))),
            height: common(rows().map(|i| pt(i.rect.height()))),
            gap: common(d.groups.iter().flat_map(|g| g.items.windows(2)).map(|w| gap(&w[0], &w[1])).filter(|g| *g > 0)),
            header: common(d.groups.iter().map(|g| pt(g.header.height()))),
        }
    }
}

fn gap(a: &Item, b: &Item) -> i64 {
    pt(b.rect.top() - a.rect.bottom())
}

/// The design of a page as text.
pub(super) fn write(d: &Design) -> String {
    let cols = Columns::of(d);
    let mut out = vec![
        format!("The design of the {:?} page (#9679). The test op_page_design compares the page with this file.", d.kind),
        format!("pane {} wide", pt(d.pane.width())),
        format!("label column from {} to {}, control column from {} to {}", cols.label, cols.control, cols.control, cols.right),
        format!("control {} high, gap {}, group header {} high", cols.height, cols.gap, cols.header),
        String::new(),
        "[header]".to_owned(),
    ];
    let bare = |i: &Item| format!("  {} {:?}", control(i.role), plain(&i.label));
    out.extend(d.top.iter().map(bare));
    for g in &d.groups {
        out.push(String::new());
        out.push(format!("[group] {}", g.title));
        let mut last: Option<&Item> = None;
        for i in &g.items {
            out.push(line(d, &cols, last, i));
            last = Some(i);
        }
    }
    out.push(String::new());
    out.push("[action bar]".to_owned());
    out.extend(d.bar.iter().map(bare));
    out.push(String::new());
    out.join("\n")
}

fn line(d: &Design, cols: &Columns, last: Option<&Item>, i: &Item) -> String {
    let name = if i.egui_fold { "egui fold" } else { control(i.role) };
    let mut s = format!("  {name} {:?}", plain(&i.label));
    if is_input(i.role) {
        // `[0]` is the value of an optional field: its switch has the plain path.
        let fields: Vec<String> = i.fields.iter().map(|f| f.replace(".[0]", " (value)")).collect();
        s.push_str(&if fields.is_empty() { " -> no field of the operation".to_owned() } else { format!(" -> {}", fields.join(", ")) });
        let (left, right) = (pt(i.rect.left() - d.pane.left()), pt(i.rect.right() - d.pane.left()));
        if (left, right) != (cols.control, cols.right) {
            s.push_str(&format!("  at {left} to {right}"));
        }
        if let Some(label) = i.caption.map(|c| pt(c.left() - d.pane.left())).filter(|l| *l != cols.label) {
            s.push_str(&format!("  label at {label}"));
        }
    }
    // Two controls of one line have no gap between them.
    if let Some(g) = last.map(|l| gap(l, i)).filter(|g| *g > 0 && *g != cols.gap) {
        s.push_str(&format!("  gap {g}"));
    }
    s
}

/// The lines of `old` that are gone (`-`) and those that are new (`+`).
pub(super) fn changed_lines(old: &str, new: &str) -> Vec<String> {
    let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let mut len = vec![vec![0_usize; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            len[i][j] = if a[i] == b[j] { len[i + 1][j + 1] + 1 } else { len[i + 1][j].max(len[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            (i, j) = (i + 1, j + 1);
        } else if j == b.len() || (i < a.len() && len[i + 1][j] >= len[i][j + 1]) {
            out.push(format!("- {}", a[i]));
            i += 1;
        } else {
            out.push(format!("+ {}", b[j]));
            j += 1;
        }
    }
    out
}

#[test]
fn a_number_is_no_part_of_the_design_and_a_changed_line_is_named() {
    assert_eq!(plain("Z 12.50 mm,\n 3 flutes"), "Z # mm, # flutes");
    assert_eq!(changed_lines("a\nb\nc", "a\nx\nc"), ["- b", "+ x"]);
    assert!(changed_lines("a\nb", "a\nb").is_empty());
}
