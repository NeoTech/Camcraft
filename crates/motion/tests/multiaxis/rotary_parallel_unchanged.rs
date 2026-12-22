//! #7472: with no stepdown, Rotary Parallel's moves and notes stay the
//! program the stepdown was measured against. Each case is the FNV-1a
//! digest of that program.
//!
//! #8142: the old pins were red on macOS arm64 and green on the Linux
//! post-merge runner. The bar was revolved with the platform `libm`,
//! and one ulp at every station changes the move count, so each host
//! hashed a different program. The bar is now revolved with
//! [`camcraft_motion::multiaxis::fixture_sin_cos`] (the crate's
//! `det_trig`). The digest still quantizes to the micron lattice, and
//! it folds two host leftovers that are not a move: a signed zero
//! prints `-0.000000`, and a value within `1e-8` of a half micron
//! (the measured host gap was `4.7e-10`) takes the side an exact half
//! takes. A one-micron move still changes the text.
//!
//! Provenance: our own fixtures; FNV-1a is a public-domain hash.

use camcraft_motion::cl::Toolpath;
use camcraft_motion::finishing3d::{Finish3DParams, FinishPattern, GapLink};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{
    AxisControl, RadialHeights, axis, fixture_sin_cos, rotary_parallel_leave,
};

/// A solid of revolution about +x from `(rho, x)` stations.
fn revolved(meridian: &[(f64, f64)], n: usize) -> Vec<Triangle> {
    let v = |j: usize, r: f64, x: f64| {
        let th = std::f64::consts::TAU * j as f64 / n as f64;
        let (s, c) = fixture_sin_cos(th);
        Point3::new(x, r * c, r * s)
    };
    let mut t = Vec::new();
    for seg in meridian.windows(2) {
        let ((ra, xa), (rb, xb)) = (seg[0], seg[1]);
        for j in 0..n {
            let (a1, a2, b1, b2) = (
                v(j, ra, xa),
                v(j + 1, ra, xa),
                v(j, rb, xb),
                v(j + 1, rb, xb),
            );
            if ra <= 1e-12 {
                t.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                t.push(Triangle::new(a1, a2, b2));
            } else {
                t.push(Triangle::new(a1, a2, b2));
                t.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    t
}

fn finish() -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Waterline,
        stepover: Some(1.0),
        tool_diameter: 4.0,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 20.0,
        retract_z: None,
        top_z: 7.0,
        bottom_z: -7.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

/// The micron lattice, plus the two readings that are not a move of the
/// program (#8142). A signed zero becomes `+0` (`{:.6?}` prints
/// `-0.000000` otherwise). A value within `1e-8` of a half micron takes
/// the side [`f64::round`] gives an exact half (away from zero): the
/// host gap measured on the old bar sat `4.7e-10` from the half, and the
/// next real offset in that program was `2.7e-5`.
fn pin_q(v: f64) -> f64 {
    if !v.is_finite() {
        return v;
    }
    let x = v * 1e6;
    let ax = x.abs();
    let n = ax.floor();
    let microns = if (ax - n - 0.5).abs() < 1e-8 {
        x.signum() * (n + 1.0)
    } else {
        x.round()
    };
    let q = microns / 1e6;
    if q == 0.0 { 0.0 } else { q }
}

/// FNV-1a, 64 bit, over each move's kind, its ends, feed, arc, pose
/// and C, then the notes. Every float goes through [`pin_q`] first.
fn digest(path: &Toolpath) -> u64 {
    let pt = |p: Point3| [pin_q(p.x), pin_q(p.y), pin_q(p.z)];
    let mut text = String::new();
    for m in &path.moves {
        let arc = m.arc.map(|a| {
            (
                pin_q(a.center.x),
                pin_q(a.center.y),
                a.ccw,
                format!("{:?}", a.plane),
            )
        });
        let axis = m.axis.map(|a| a.map(pin_q));
        text += &format!(
            "{:?}|{:.6?}|{:.6?}|{:?}|{:?}|{:?}|{:?}\n",
            m.kind,
            pt(m.from),
            pt(m.to),
            m.feed.map(pin_q),
            arc,
            axis,
            m.rotary.map(pin_q)
        );
    }
    for n in &path.notes {
        text += n;
        text.push('\n');
    }
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn case(stock: Option<&[Triangle]>, p: &Finish3DParams, c: &AxisControl, s: f64) -> (usize, u64) {
    let bar = revolved(
        &[
            (0.0, 0.0),
            (6.0, 0.0),
            (6.0, 4.0),
            (4.0, 6.0),
            (4.0, 12.0),
            (0.0, 12.0),
        ],
        48,
    );
    let ax = axis::fit(&bar).expect("the laid bar's axis");
    let path = rotary_parallel_leave(&bar, stock, None, ax, p, c, RadialHeights::default(), s)
        .expect("one pass plans");
    (path.moves.len(), digest(&path))
}

#[test]
fn with_no_stepdown_the_moves_are_those_of_main() {
    let p = finish();
    let quiet = AxisControl::default();
    let lag = AxisControl {
        lag_deg: 3.0,
        ..AxisControl::default()
    };
    let blank = revolved(&[(0.0, 0.0), (8.0, 0.0), (8.0, 12.0), (0.0, 12.0)], 48);
    let ramp = Finish3DParams {
        entry_ramp: true,
        ..p
    };
    let got = [
        case(None, &p, &quiet, 0.0),
        case(Some(&blank), &p, &quiet, 0.0),
        case(Some(&blank), &p, &quiet, 0.3),
        case(Some(&blank), &p, &lag, 0.3),
        case(Some(&blank), &ramp, &quiet, 0.0),
    ];
    // Read on the det_trig bar with `pin_q`, macOS arm64, main 137b58d5.
    // Case 1 matches case 0: the blank does not move this no-stepdown cut.
    let want: [(usize, u64); 5] = [
        (4864, 0x531a_829f_6344_e755),
        (4864, 0x531a_829f_6344_e755),
        (5204, 0x0c39_ebff_8945_2edd),
        (5204, 0x8794_d21a_71b1_2340),
        (4864, 0xa448_41db_7bad_5de7),
    ];
    assert_eq!(
        got,
        want,
        "counts and digests: {got:?} hex {:#x?}",
        got.map(|(_, h)| h)
    );
}

#[test]
fn a_half_micron_tie_and_a_signed_zero_read_as_one_value() {
    assert_eq!(
        pin_q(-1e-15).to_bits(),
        0,
        "a negative dust must not print as -0.000000"
    );
    let half = 4_009_583.5 / 1e6;
    let under = (4_009_583.5 - 4.7e-10) / 1e6;
    let over = (4_009_583.5 + 4.7e-10) / 1e6;
    assert_eq!(
        pin_q(under),
        pin_q(half),
        "the measured host gap under a half"
    );
    assert_eq!(
        pin_q(over),
        pin_q(half),
        "the measured host gap over a half"
    );
    // The next cluster in the old program sat 2.7e-5 below a half, outside
    // the 1e-8 band, so ordinary rounding takes the other micron.
    let next = (4_009_583.5 - 2.7e-5) / 1e6;
    assert_ne!(
        pin_q(next),
        pin_q(half),
        "2.7e-5 below a half is outside the host band"
    );
}
