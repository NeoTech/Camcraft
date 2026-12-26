//! The lead driver's judge (#8079): a lead that cannot be judged is never
//! written. The programs are pinned by `tests/rotary_flow/lead_beside_steel`.

use super::*;
use super::super::rotary_flow_unwrap::basis;

#[derive(Debug)]
struct Clear;

impl LeadSteel for Clear {
    fn strikes(&self, _: &Toolpath) -> Option<String> {
        None
    }
}

#[test]
fn a_lead_whose_moves_cannot_be_judged_is_held_with_the_reason() {
    let ax = Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) };
    let (b, c) = (basis(&ax).unwrap(), AxisControl::default());
    let mut emit = Emitter::new(&ax, &b, &c, 2.0, 20.0, 500.0, 200.0);
    let mut ld = Leads::new(RotaryLead::TangentLine { length: 1.0 }, (&[], &[]), 20.0, 0.01, "Rotary Flow").judged((Some(&Clear), 0.0));
    let why = ld.clear(&emit, |_| Ok(())).unwrap_err();
    assert!(why.contains("could not be judged") && why.contains("not opened"), "{why}");
    emit.open(Point3::new(3.0, 0.0, 9.0)).unwrap();
    assert_eq!(ld.clear(&emit, |_| Ok(())), Ok(()));
    let why = ld.clear(&emit, |_| Err(GenError::Invalid("no pose".into()))).unwrap_err();
    assert!(why.contains("could not be judged") && why.contains("no pose"), "{why}");
    assert_eq!(ld.held, 2);
}
