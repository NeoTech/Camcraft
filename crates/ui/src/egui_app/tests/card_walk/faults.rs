//! What is wrong with one drawn page. Provenance: our own layout law.

use super::*;

/// What is wrong with the pane as it is drawn now.
pub(super) fn faults(h: &H, page: &str, seen: &mut Seen, out: &mut BTreeMap<Fault, Place>) {
    let pane = h.get_by_role_and_label(Role::Pane, "Properties");
    let room = pane.rect();
    // How often each fault stands on this page, and where the first one is.
    let mut now = BTreeMap::<Fault, (usize, String)>::new();
    let mut bad = |kind: &'static str, words: &str, at: String| {
        now.entry((kind, page.to_owned(), words.replace(['|', ';', '\n'], " "))).or_insert((0, at)).0 += 1;
    };
    let drawn = probe::drawn();
    let inputs: Vec<(Role, String, egui::Rect)> = pane
        .children_recursive()
        .filter(|n| matches!(n.accesskit_node().role(), Role::SpinButton | Role::ComboBox | Role::TextInput | Role::MultilineTextInput | Role::CheckBox | Role::Slider))
        .filter(|n| n.accesskit_node().bounding_box().is_some())
        .map(|n| (n.accesskit_node().role(), n.accesskit_node().label().unwrap_or_default(), n.rect()))
        .collect();
    // A text of the pane, also where its clip hides all of it; a text of the view behind the pane
    // has the clip of the view. The pane is not taller than a page of 4,000 points: what stands
    // below its end is scrolled and not cut.
    let all: Vec<Text> = texts(h).into_iter().filter(|t| {
            // It starts in the pane, or its middle is there. The view behind the pane has a clip
            // that starts left of it, and its texts under the pane are covered and not cut.
            let here = room.expand(SLACK);
            let mine = here.contains(t.at.center()) || here.contains(t.at.left_center() + Vec2::new(1.0, 0.0));
            mine && (t.clip.intersects(t.at) || t.clip.left() >= here.left() - 8.0)
        }).collect();
    let end = all.iter().filter(|t| t.clip.height() > 2000.0).map(|t| t.clip.bottom()).fold(f32::INFINITY, f32::min);
    let mine: Vec<Text> = all.into_iter().filter(|t| t.at.bottom() <= end || t.at.top() > end + 12.0 && t.clip.is_positive()).collect();
    // The one button that changes the unit of its field has that unit for its name.
    let changes_the_unit = |at: egui::Pos2| drawn.rows.iter().any(|r| r.label == "Spindle speed" && r.control.contains(at));
    for t in &mine {
        // No side of it is outside its clip or the pane, and it is not wholly gone.
        let clip = t.clip.intersect(room.expand2(Vec2::new(SLACK, f32::INFINITY)));
        let inside = clip.is_positive() && egui::Rect::from_min_max(clip.min - Vec2::new(1.5, SLACK), clip.max + Vec2::new(1.5, SLACK)).contains_rect(t.at);
        if t.cut || t.broken || !inside {
            bad(CUT, &t.words, format!("{:?} in {:?}", t.at, t.clip));
        }
        // A list that shows no word of its name says nothing.
        if t.words.trim() == "\u{2026}" && inputs.iter().any(|(_, _, r)| r.contains(t.at.center())) {
            bad(CUT, "a list shows no word", format!("{:?}", t.at));
        }
        let in_a_field = inputs.iter().any(|(role, _, r)| *role != Role::CheckBox && r.contains(t.at.center()));
        if UNITS.contains(&t.words.trim()) && !in_a_field && !changes_the_unit(t.at.center()) {
            bad(UNIT, &t.words, format!("{:?}", t.at));
        }
    }
    for t in mine.iter().filter(|t| t.words.starts_with("  ")) {
        if !inputs.iter().any(|(_, _, r)| r.contains(t.at.center())) {
            bad(EDGE, t.words.trim(), format!("{:?} starts with spaces", t.at));
        }
    }
    for (i, a) in mine.iter().enumerate() {
        for b in mine.iter().skip(i + 1) {
            let both = a.at.intersect(b.at);
            if both.width() > 2.0 && both.height() > 4.0 && (a.words != b.words || a.at.min.distance(b.at.min) > 1.0) {
                bad(OVER, &format!("{} / {}", a.words, b.words), format!("{:?} and {:?}", a.at, b.at));
            }
        }
    }
    // Two rows of one name in one place would share what the user typed when one of them goes.
    for name in &drawn.twice {
        bad(TWICE, name, "two rows of this name in one place".into());
    }
    // No identity is given two times in a frame: egui says so for what takes a click, and each row
    // for what it gives out itself.
    for t in texts(h).iter().filter(|t| t.words.contains(" ID ") && [" use of widget", " use of "].iter().any(|w| t.words.contains(w))) {
        bad(TWICE, "an identity", format!("{} at {:?}", t.words, t.at));
    }
    let mut ids = BTreeMap::new();
    for (id, of) in &drawn.ids {
        if let Some(first) = ids.insert(id.value(), of) {
            bad(TWICE, "an identity", format!("{id:?} of {first:?} and of {of:?}"));
        }
    }
    // Two texts of one page never have the same short form.
    let mut forms = BTreeMap::<&str, BTreeSet<&str>>::new();
    for (whole, shown) in &drawn.forms {
        forms.entry(shown).or_default().insert(whole);
    }
    // A header with no room for a fact beside its title has "..." or nothing there: no name to mix up.
    for (shown, whole) in forms.iter().filter(|(shown, whole)| whole.len() > 1 && !matches!(shown.trim(), "" | "\u{2026}")) {
        bad(SAME, shown, format!("{whole:?}"));
    }
    // Most rows give the edge of the page; the others are named.
    let edge = |r: &probe::Row| (r.control.left() * 2.0).round() as i64;
    let mut edges = BTreeMap::<i64, usize>::new();
    for r in &drawn.rows {
        *edges.entry(edge(r)).or_default() += 1;
    }
    let first = edges.iter().max_by_key(|(_, n)| **n).map_or(0, |(x, _)| *x);
    for r in &drawn.rows {
        if (edge(r) - first).abs() > 1 {
            bad(EDGE, &r.label, format!("starts at {:.0}, the others at {:.0}", r.control.left(), first as f32 / 2.0));
        }
        // The field itself starts where its row gives it the place.
        let inside = inputs.iter().filter(|(_, _, at)| r.control.expand(1.0).contains(at.center())).map(|(_, _, at)| at.left()).fold(f32::INFINITY, f32::min);
        if inside.is_finite() && (inside - r.control.left()).abs() > 0.6 {
            bad(EDGE, &r.label, format!("the field starts at {inside:.1}, its row gives {:.1}", r.control.left()));
        }
        if names_a_unit(&r.label) {
            bad(UNIT, &r.label, "the unit is in the label".into());
        }
        if !r.help && !r.label.is_empty() {
            bad(HELP, &r.label, String::new());
        }
    }
    for n in pane.children_recursive().filter(|n| n.accesskit_node().role() == Role::Button && n.accesskit_node().bounding_box().is_some()) {
        if n.rect().right() > room.right() + SLACK || n.rect().left() < room.left() - SLACK {
            bad(CUT, &format!("button {}", n.accesskit_node().label().unwrap_or_default()), format!("{:?} in {room:?}", n.rect()));
        }
    }
    for (role, label, at) in &inputs {
        if label.trim().is_empty() {
            bad(NAME, &format!("{role:?}"), format!("{at:?}"));
        }
        // A field stands in a row, and is the shared number, list or text field.
        let row = drawn.rows.iter().any(|r| r.control.expand(1.0).contains(at.center()));
        let shared = matches!(role, Role::CheckBox | Role::Slider) || drawn.fields.iter().any(|f| f.expand(1.0).contains(at.center()));
        if !row || !shared {
            bad(OWN, &format!("{role:?} {label}"), format!("{} {at:?}", if row { "not the shared field" } else { "in no row" }));
        }
    }
    // The fields that must show their unit.
    for n in pane.children_recursive().filter(|n| n.accesskit_node().role() == Role::SpinButton) {
        let (label, value) = (n.accesskit_node().label().unwrap_or_default(), n.accesskit_node().value().unwrap_or_default());
        if let Some((name, (mm, inch))) = WITH_UNIT.iter().find(|(w, _)| *w == label) {
            let inches = h.state().state.units() == Unit::Inches;
            seen.with_unit.insert((name, inches));
            if !(if inches { inch } else { mm }).iter().any(|u| value.strip_suffix(u).is_some_and(|v| v.trim_end().parse::<f64>().is_ok())) {
                bad(UNIT, &label, format!("its text is {value:?}"));
            }
        }
    }
    let lang = camcraft_i18n::lang().tag();
    for (fault, (n, at)) in now {
        let place = out.entry(fault).or_insert_with(|| (BTreeMap::new(), at));
        let most = place.0.entry(lang).or_default();
        *most = n.max(*most);
    }
    seen.pages += 1;
    seen.words += mine.len();
    seen.fields += inputs.len();
    seen.rows += drawn.rows.len();
}
