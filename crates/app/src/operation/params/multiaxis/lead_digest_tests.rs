//! #8079: the pass lead's stamp bytes. The half circle hashes as the
//! two forms main wrote (Rotary Flow's one tagged write, Rotary Guided's
//! tag then radius), so a saved op keeps its stamp; the new shapes and
//! sizes each hash apart; off adds nothing.

use std::hash::{DefaultHasher, Hasher};

use super::*;

fn of(f: impl FnOnce(&mut DefaultHasher)) -> u64 {
    let mut h = DefaultHasher::new();
    h.write(b"head");
    f(&mut h);
    h.finish()
}

#[test]
fn the_half_circle_hashes_as_main_wrote_it_and_the_new_shapes_apart() {
    let tag = b"rotary-guided-tangential-lead";
    let half = of(|h| w_lead(h, tag, RotaryLead::Tangential { radius: 2.0 }));
    // Rotary Flow's form on main: one write of the tag and the bits.
    assert_eq!(half, of(|h| w_tagged(h, tag, Some(2.0))));
    // Rotary Guided's form on main: the tag, then the radius bits.
    assert_eq!(half, of(|h| {
        h.write(tag);
        h.write(&2.0f64.to_bits().to_le_bytes());
    }));
    assert_eq!(of(|h| w_lead(h, tag, RotaryLead::None)), of(|_| {}), "off adds no bytes");
    let all = [
        half,
        of(|h| w_lead(h, tag, RotaryLead::TangentArc { radius: 2.0 })),
        of(|h| w_lead(h, tag, RotaryLead::TangentLine { length: 2.0 })),
        of(|h| w_lead(h, tag, RotaryLead::TangentArc { radius: 2.5 })),
        of(|h| w_lead(h, tag, RotaryLead::TangentLine { length: 2.5 })),
    ];
    for (i, a) in all.iter().enumerate() {
        assert!(all[i + 1..].iter().all(|b| b != a), "shape {i} hashes like another");
    }
}
