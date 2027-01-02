//! The five trial changes of #9679: each one is red. They change the design
//! that was read, as the page would draw it.
//! Provenance: our own tests; no vendor material.

use camcraft_app::operation::OpType;

use super::read::{Design, Item, is_input};
use super::{page, text};

fn contour() -> Design {
    Design::read(&mut page(OpType::Contour), OpType::Contour)
}

fn first_input(d: &Design, group: usize) -> Item {
    d.groups[group].items.iter().find(|i| is_input(i.role) && !i.fields.is_empty()).expect("a field").clone()
}

#[test]
fn each_trial_change_of_the_design_is_red() {
    let design = contour();
    let held = text::write(&design);
    assert!(design.faults().is_empty(), "{:?}", design.faults());

    let mut renamed = design.clone();
    renamed.groups[2].title = "Levels".to_owned();
    assert_eq!(text::changed_lines(&held, &text::write(&renamed)), ["- [group] Heights", "+ [group] Levels"]);
    assert_eq!(renamed.faults().len(), 1, "the table does not know the name");

    let mut twice = design.clone();
    let mut second = first_input(&twice, 0);
    second.label = "Second field".to_owned();
    twice.groups[3].items.push(second);
    assert!(twice.faults().iter().any(|f| f.contains("two controls of one field")), "{:?}", twice.faults());

    let mut moved = design.clone();
    let row = moved.groups[2].items.pop().expect("a row");
    moved.groups[3].items.push(row);
    let changed = text::changed_lines(&held, &text::write(&moved));
    assert!(changed.iter().any(|l| l.starts_with("- ")) && changed.iter().any(|l| l.starts_with("+ ")), "{changed:?}");

    let mut folded = design.clone();
    let mut header = first_input(&folded, 0);
    (header.label, header.egui_fold) = ("More".to_owned(), true);
    folded.groups[3].items.push(header);
    let new: Vec<_> = folded.old_parts().difference(&design.old_parts()).cloned().collect();
    assert_eq!(new, ["fold More"], "a fold header of egui in a group");

    let mut wide = design.clone();
    for i in wide.groups.iter_mut().flat_map(|g| &mut g.items).filter(|i| is_input(i.role)) {
        i.rect.min.x += 6.0;
    }
    let changed = text::changed_lines(&held, &text::write(&wide));
    assert!(changed.iter().any(|l| l.starts_with("+ label column from")), "{changed:?}");
}
