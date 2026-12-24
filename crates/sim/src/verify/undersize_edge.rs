//! #8172: the solid law's cutting edge at an undersize wall (a negative
//! stock to leave on a model source).
//!
//! The undersize sets the tool axis `under` closer to the wall than its
//! radius, so the part may come within `radius - under` of the axis and no
//! closer - the wall. Granting `under` radially at every height (the plain
//! [`super::SolidLaw::allow`]) is that law only where the profile is the full
//! radius. Where the profile is narrower (a corner radius, a ball, a
//! cone), the profile less `under` shrinks to nothing above the tip, and a dive
//! into a floor under the axis reads as a radial bite smaller than the
//! grant: hidden. So the edge is judged as its own profile capped at
//! `radius - under`, at the plain tolerance: where the profile is wider
//! than the undersize leaves room for, the cap is the wall's distance;
//! where it is narrower, the profile itself holds, a floor included.
//!
//! The cap never reads less than the plain grant (`min(rho, radius -
//! under) >= rho - under`), so every move the grant convicts, this
//! convicts; at no undersize it is the edge itself. Our own derivation;
//! no vendor source.

use super::probe::{Atom, Prof};

/// The cutting edge and its (tip, radial) allowances for the solid law.
/// `tip` is the tip allowance a caller asked for (`None`: as `allow`),
/// `allow` the radial one. When `tip` is below `allow` by an undersize
/// `allow - tip` that leaves the axis off the wall (`radius` more than the
/// undersize), the edge comes back capped at `radius - (allow - tip)` and
/// judged at `tip` both ways; else unchanged, at `(tip, allow)`.
pub(super) fn edge_law(edge: Vec<Atom>, radius: f64, tip: Option<f64>, allow: f64) -> (Vec<Atom>, (f64, f64)) {
    let tip = tip.filter(|t| t.is_finite()).map_or(allow, |t| t.clamp(0.0, allow));
    let cap = radius - (allow - tip);
    if !(tip < allow && cap.is_finite() && cap > 0.0) {
        return (edge, (tip, allow));
    }
    (edge.iter().flat_map(|a| capped(a, cap)).collect(), (tip, tip))
}

/// `a` with its profile capped at `cap`: the atom where it is no wider,
/// else its part below the height its profile reaches `cap` and a band of
/// radius `cap` above. Exact for the profiles that never narrow upward
/// (a band, a bull nose or ball corner, a cone); an undercut head's is
/// read as the band over its whole height (wider: it can only over-report).
fn capped(a: &Atom, cap: f64) -> Vec<Atom> {
    if a.rho_max() <= cap {
        return vec![*a];
    }
    let band = |z0: f64, seat: bool| Atom { z0, z1: a.z1, prof: Prof::Flat(cap), cap: a.cap, seat };
    if !matches!(a.prof, Prof::Flat(_) | Prof::Bull { .. } | Prof::Cone { .. }) || a.rho(a.z0) >= cap {
        return vec![band(a.z0, a.seat)];
    }
    // The least height whose radius reaches `cap`, from above (bisection
    // on a profile that never narrows upward).
    let (mut lo, mut hi) = (a.z0, a.z1);
    for _ in 0..64 {
        let mid = 0.5 * (lo + hi);
        if a.rho(mid) >= cap { hi = mid } else { lo = mid }
    }
    vec![Atom { z0: a.z0, z1: hi, prof: a.prof, cap: false, seat: a.seat }, band(hi, false)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bull(r: f64, cr: f64, fl: f64) -> Vec<Atom> {
        vec![
            Atom { z0: 0.0, z1: cr, prof: Prof::Bull { flat: r - cr, cr }, cap: false, seat: false },
            Atom { z0: cr, z1: fl, prof: Prof::Flat(r), cap: false, seat: false },
        ]
    }

    /// The capped profile at height `z`, as the law reads it.
    fn rho_at(atoms: &[Atom], z: f64) -> f64 {
        atoms.iter().filter(|a| a.z0 <= z && z <= a.z1).map(|a| a.rho(z)).fold(0.0, f64::max)
    }

    #[test]
    fn no_undersize_is_the_edge_itself() {
        let (e, law) = edge_law(bull(5.0, 1.0, 20.0), 5.0, Some(0.01), 0.01);
        assert_eq!(law, (0.01, 0.01));
        assert_eq!(e.len(), 2);
        let (_, law) = edge_law(bull(5.0, 1.0, 20.0), 5.0, None, 0.3);
        assert_eq!(law, (0.3, 0.3), "no tip asked: the plain grant");
    }

    #[test]
    fn an_undersize_caps_the_profile_and_keeps_the_tip() {
        // Bull nose r 5 R1 at 0.5 under: the corner reaches 4.5 at a
        // height of its own; at 4.5 under the cap (0.5) is below the flat.
        for (under, cap) in [(0.5, 4.5), (4.5, 0.5)] {
            let (e, law) = edge_law(bull(5.0, 1.0, 20.0), 5.0, Some(0.01), 0.01 + under);
            assert_eq!(law, (0.01, 0.01));
            for z in [0.0, 0.05, 0.3, 0.6, 1.0, 5.0, 20.0] {
                let want = bull(5.0, 1.0, 20.0).iter().filter(|a| a.z0 <= z && z <= a.z1).map(|a| a.rho(z)).fold(0.0, f64::max).min(cap);
                assert!((rho_at(&e, z) - want).abs() < 1e-9, "under {under} z {z}: {} vs {want}", rho_at(&e, z));
            }
            // Never narrower than the plain grant's shrunk profile.
            for z in [0.0, 0.2, 0.9, 3.0] {
                assert!(rho_at(&e, z) >= rho_at(&bull(5.0, 1.0, 20.0), z) - under - 1e-12);
            }
        }
    }

    #[test]
    fn the_axis_on_or_past_the_wall_keeps_the_plain_law() {
        let (e, law) = edge_law(bull(5.0, 1.0, 20.0), 5.0, Some(0.01), 5.01);
        assert_eq!((e.len(), law), (2, (0.01, 5.01)));
    }
}

#[cfg(test)]
#[path = "undersize_edge_tests.rs"]
mod law_tests;
