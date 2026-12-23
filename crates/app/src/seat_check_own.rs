//! The workholding of a setup that starts from its own stock (#8378, `seat_check`).
//! A fit reads that stock one time. When the stock then changes, the fixture stays
//! where it was, and on the machine the part lies down on it: the jaws stand higher
//! on the part, or nearer to it, than the fixture checks read.
//!
//! - **The same rule as for a stock that is taken over**, and the same answers:
//!   seat it again, or say that the part hangs.
//! - **A hold is a measured distance.** What cannot be judged is said only.
//! - **Not judged here**: an imported or drawn fixture, whose seat nobody knows,
//!   and a gap between two fixtures (#8329). They give no new words.
//! - **A document that declares no setup** has one stock and one set of fixtures:
//!   its setup name is empty.
//!
//! Provenance: our own design over `held_stock` and the rules of `seat_check`.

use flecs_ecs::prelude::World;

use super::{Finding, NOT_CHECKED, NOT_KNOWN, Scene, finding, has_seat, inside, is_plain, judged, steel_of};
use crate::held_stock;
use crate::seat_check::Level;

/// Judge setup `declared` against its own stock; `None`: no setup is declared.
pub(super) fn of_setup(world: &World, declared: Option<&str>, out: &mut Vec<Finding>) {
    let tagged = steel_of(world, declared);
    if tagged.iter().all(|s| is_plain(&s.def)) {
        return;
    }
    let setup = declared.unwrap_or_default().to_owned();
    let read = held_stock::own(world, declared).and_then(|h| match h {
        Some(h) => h.whole().map(|all| Some((h, all))),
        None => Ok(None),
    });
    let (held, all) = match read {
        Ok(Some(ok)) => ok,
        Ok(None) => return,
        Err(why) => {
            for s in tagged.iter().filter(|s| has_seat(&s.def)) {
                let what = format!("its seat cannot be judged: {why}");
                out.push(finding(&s.name, &setup, &setup, Level::Unchecked, NOT_KNOWN, what));
            }
            return;
        }
    };
    let scene = Scene { held, all, tagged, setup, word: None };
    let mut found = Vec::new();
    judged::steel(&scene, &mut found);
    inside::steel_inside(world, &scene, &mut found);
    // Words that rest on a fixture with no known seat, or on the stack.
    found.retain(|f| f.level != Level::Unchecked || (f.kind == NOT_CHECKED && !f.by_eye()));
    out.extend(found);
}
