//! The Transfer operation's stored parameters (#4599 part b2): the part goes from the setup the
//! operation belongs to (stage 1, on one work spindle) to `to_setup` (stage 2, on another work
//! spindle). Our own domain model of the pick-off sequence in
//! docs/decisions/4599-sub-spindle.md 4.3; no vendor material consulted.
//!
//! Without a part-off cut the operation cuts nothing: its path is empty, and the post writes the
//! part-transfer record at its place in the program. With a cut (`part_off`, b3) it generates
//! that cut with the Part law, and the record comes before the cut. The checks against the world (the setups, the machine's work
//! spindles and the sub-spindle's travel) are in `operation::transfer`.

use super::height::{Height, HeightReference};

/// One hand-off, in mm, rpm and degrees.
#[derive(Clone, Debug, PartialEq)]
pub struct TransferOp {
    /// The stage-2 setup: the one that runs on the receiving work spindle.
    pub to_setup: String,
    /// The speed both spindles turn at while the part changes hands, rpm.
    pub sync_rpm: f64,
    /// The C phase angle the two spindles sync to, degrees in [0, 360); `None` turns phase
    /// sync off.
    pub phase_deg: Option<f64>,
    /// The receiving spindle's Z where its chuck grips (machine coordinates of its Z axis), mm.
    pub pickoff_z: f64,
    /// How much of the part the receiving chuck grips, mm.
    pub grip_length: f64,
    /// The receiving spindle's Z after it withdraws with the part, mm.
    pub withdraw_z: f64,
    /// Step 4 of the sequence: a push-off or torque-skip seat check after the clamp.
    pub seat_check: bool,
    /// Step 6: the receiving spindle withdraws under a torque limit to prove the part is cut off.
    pub sever_check: bool,
    /// Step 8: the part goes to the part catcher after the withdraw.
    pub unload: bool,
    /// Step 5 (#4599 b3): the part-off cut that this transfer owns, generated with the Part law
    /// between the clamp and the withdraw. `None`: the transfer cuts nothing. The
    /// giving chuck still holds the part, and opens before the withdraw.
    pub part_off: Option<super::part_off::PartOffCut>,
}

impl TransferOp {
    /// The seed a new Transfer starts from: no stage-2 setup named yet (the door refuses it
    /// until one is), a slow sync speed, phase sync off, and none of the optional steps.
    #[must_use]
    pub fn seed() -> Self {
        Self {
            to_setup: String::new(),
            sync_rpm: 500.0,
            phase_deg: None,
            pickoff_z: 0.0,
            grip_length: 10.0,
            withdraw_z: 0.0,
            seat_check: false,
            sever_check: false,
            unload: false,
            part_off: None,
        }
    }

    /// The Part parameters of the owned cut, or `None` when the transfer states no cut.
    #[must_use]
    pub fn part_params(&self) -> Option<super::params::OpParams> {
        self.part_off.as_ref().map(super::part_off::PartOffCut::part_params)
    }

    /// The clearance every height reader asks of a kind. A transfer states no heights and
    /// moves no tool; the seed's own clearance (25 above the stock top) stands in, so a retype
    /// from a Transfer carries a safe plane, never a zero.
    #[must_use]
    pub fn clearance() -> Height {
        Height::of(HeightReference::TopOfStock, 25.0)
    }
}
