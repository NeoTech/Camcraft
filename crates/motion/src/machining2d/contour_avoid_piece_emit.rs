//! Open/clipped contour piece emission for "Do not touch" (#3344, #8472, #8648),
//! split from `contour_avoid_piece.rs` to stay within the 400-line law.
//! Provenance: clean-room per-level keep-out emission for trimmed contour pieces;
//! no vendor material consulted.

use crate::cl::PathBuilder;
use crate::geo2d::{Point2, Region};
use crate::links::Link;

use super::super::arcs::{Seg, push_segs};
use super::super::contour::{ContourParams, Lead, PreparedBand};
use super::super::contour_avoid_clip::{Clip, clip_polyline, safe_walk, segs_clear_of, segs_cross_prior};
use super::super::contour_avoid_stock::stock_planes;
use super::super::contour_entry::{Engage, crosses, flatten, say, seam_leads};
use super::super::contour_link::{guard, ring_link};
use super::super::contour_step::{Step, engage_level};
use super::super::face::GenError;
use super::super::fillet::{Legal, fillet_corners};
use super::super::lead_ext::extend_leads;
use super::super::levels::{Cert, Motion};
use super::super::tab_leads::{TAB_LEAD_BESIDE, TAB_LEAD_IN, TAB_LEAD_OUT, carried_link_hop, carried_safe_z};
use super::AvoidSink;

/// The stock cap a clipped wall dive may rapid to (#4131), or `None` when
/// the frame is upright, the lead fitted, or the cap is not above the
/// scalar entry top. `stock_top` is set for every job (#2004); only a
/// tilted frame uses it as this rapid stop.
fn clipped_rapid_cap(p: &ContourParams, lead: &[Seg], inside: bool) -> Option<f64> {
    if inside || !lead.is_empty() || !p.links.approach.rapid_at_stock_cap {
        return None;
    }
    let top = p.entry_top();
    p.links.approach.stock_top.filter(|s| s.is_finite() && *s > top + 1e-9)
}

/// The leads of an open piece. A piece of a tabbed level has none (#8472):
/// it starts and ends beside a tab or the item, where the levels above left
/// the stock at its full height, and the tab fit did not measure a lead there.
/// Only the second reason is true where no level of the ring is whole (#8600).
/// Returns `(entry, lead, lead_off, dropped_in, dropped_out)` (#8648).
fn piece_leads(
    walk: &[Seg],
    sub: &[Point2],
    (tabbed, first_tabbed): (bool, bool),
    p: &ContourParams,
    legal: &Legal,
    notes: &mut Vec<String>,
) -> (Point2, Vec<Seg>, Vec<Seg>, bool, bool) {
    if tabbed {
        let dropped = p.lead != Lead::None;
        if dropped && first_tabbed {
            say(notes, TAB_LEAD_BESIDE.into());
        } else if dropped {
            say(notes, TAB_LEAD_IN.into());
            say(notes, TAB_LEAD_OUT.into());
        }
        return (sub[0], Vec::new(), Vec::new(), dropped, dropped);
    }
    let (entry, lead, lead_off) = seam_leads(walk, sub, p, legal, notes);
    let (entry, lead, lead_off) = extend_leads(entry, lead, lead_off, walk, sub, p, legal, notes);
    (entry, lead, lead_off, false, false)
}

#[allow(clippy::too_many_arguments)]
pub(in crate::machining2d) fn push_open_piece(
    b: &mut PathBuilder,
    piece: &[Point2],
    z: f64,
    hop_z: f64,
    inside: bool,
    (tabbed, first_tabbed): (bool, bool),
    first_level: bool,
    p: &ContourParams,
    band: &PreparedBand,
    legal_cut: &Legal,
    legal_entry: &Legal,
    ko_cut: &Region,
    ko_entry: &Region,
    center_avoid: &Region,
    cert_avoid: &Cert<'_>,
    m: &Motion,
    prior_z: &mut Vec<Vec<Point2>>,
    dives: &mut (f64, Vec<Vec<Point2>>),
    last_leads: &mut Vec<Vec<Point2>>,
    sink: &mut AvoidSink,
) -> Result<(), GenError> {
    let sub_pieces = if ko_entry.contains(piece[0]) || ko_entry.contains(piece[piece.len() - 1]) {
        match clip_polyline(piece, ko_entry, false) {
            Clip::Unclipped => vec![piece.to_vec()],
            Clip::AllBlocked => {
                sink.clipped_any = true;
                return Ok(());
            }
            Clip::Pieces(ps) => {
                sink.clipped_any = true;
                ps
            }
        }
    } else {
        vec![piece.to_vec()]
    };

    for sub in sub_pieces {
        let mut walk = safe_walk(&sub, p, legal_cut, ko_cut);
        if super::super::tab_round::each_cut(p) {
            let (filleted, t) = fillet_corners(&walk, sub[0], p.tool_diameter * 0.5, p.tolerance, legal_cut);
            if segs_clear_of(sub[0], &filleted, ko_cut) {
                walk = filleted;
                sink.tally.add(t);
            }
        }
        let (mut entry, mut lead, mut lead_off, dropped_in, dropped_out) =
            piece_leads(&walk, &sub, (tabbed, first_tabbed), p, legal_entry, &mut sink.lead_notes);
        if !segs_clear_of(entry, &lead, ko_cut) || ko_entry.contains(entry) || segs_cross_prior(entry, &lead, prior_z) {
            lead.clear();
            entry = sub[0];
        }
        if ko_entry.contains(entry) || ko_cut.contains(entry) {
            sink.clipped_any = true;
            continue;
        }
        let end = sub[sub.len() - 1];
        let exit_end = flatten(end, &lead_off).last().copied().unwrap_or(end);
        if !segs_clear_of(end, &lead_off, ko_cut)
            || ko_entry.contains(exit_end)
            || segs_cross_prior(end, &lead_off, prior_z)
            || crosses(entry, &lead, end, &lead_off)
        {
            lead_off.clear();
        }
        let e2 = Point2::new(entry.x, entry.y);
        let here = vec![flatten(e2, &lead), flatten(end, &lead_off)];
        let link_leads: Vec<Vec<Point2>> = std::mem::replace(last_leads, here.clone()).into_iter().chain(here).collect();
        let ap = &p.links.approach;
        let lf = ap.lead_feed(p.feed);
        let lead_top = if ap.lead_height > 0.0 && !lead.is_empty() { z + ap.lead_height } else { z };
        // #6254: a level transition applies only from one level down to the
        // next; the first level's pieces read the asked entry, as
        // `ring_entry` and the ring link of `emit_band_avoid` do.
        let arm = if sink.first_entry || first_level { p.entry } else { p.links.arm(p.entry) };
        // #4131: a refused lead parks the dive on the wall. A tilted frame's
        // stock cap sits above the scalar entry top, so a rapid to that top
        // meets the part. Stop the rapid at the cap. A lead that fitted
        // starts out in the air, and keeps the scalar stop.
        let rapid_cap = clipped_rapid_cap(p, &lead, inside);
        let safe_carried = carried_safe_z(p);
        let mut lifted = None;
        if !sink.first_entry {
            // #8397: this piece can start, run or end where the levels above
            // left stock standing. It is then cut one stepdown at a time.
            let paths = [flatten(e2, &lead), flatten(sub[0], &walk), flatten(end, &lead_off)];
            sink.opened.read(b.moves());
            let (top, tool_r) = (super::super::contour_arc_lane::stock_ceiling(p), p.tool_diameter * 0.5);
            let mut planes = stock_planes(&sink.opened, top, p.stepdown, tool_r, &[&paths[0], &paths[1], &paths[2]], z);
            planes.pop();
            // A keep-down link feeds straight to the lead-in at depth: it
            // stays down only where that line is opened too.
            let at = Point2::new(b.at().x, b.at().y);
            if p.links.pass == Link::KeepDown
                && (!planes.is_empty() || stock_planes(&sink.opened, top, p.stepdown, tool_r, &[&[at, e2]], z).len() > 1)
            {
                sink.lifted.lift("the link would have cut more than one stepdown deep", at, z);
                let mut c = p.clone();
                c.links.pass = Link::Retract;
                lifted = Some(c);
            }
            if lead_top > z {
                say(
                    &mut sink.lead_notes,
                    "lead: the lead height stands down at a later piece beside 'Do not touch' - the tool dives to the level and the lead-in is flat".into(),
                );
            }
            let p = lifted.as_ref().unwrap_or(p);
            for (i, pz) in planes.into_iter().enumerate() {
                let cap = if i == 0 { rapid_cap } else { None };
                let (_, pass_hop) = carried_link_hop(hop_z, safe_carried, sink.prev_dropped_out, i == 0 && dropped_in);
                ring_link(b, p, legal_cut, &[&band.plan, &link_leads, prior_z], e2, pz, pass_hop, tabbed, &mut sink.lifted, false, Some(arm), cap);
                push_segs(b, &lead, pz, lf);
                push_segs(b, &walk, pz, p.feed);
                push_segs(b, &lead_off, pz, p.feed);
                sink.prev_dropped_out = dropped_out;
            }
        }

        if !sink.first_entry {
            let p = lifted.as_ref().unwrap_or(p);
            let cut_dives = if dives.0.to_bits() == z.to_bits() { dives.1.as_slice() } else { &[] };
            // #6254: the dive into a later piece names its stand-in for `arm`.
            let (_, link_hop) = carried_link_hop(hop_z, safe_carried, sink.prev_dropped_out, dropped_in);
            ring_link(b, p, legal_cut, &[&band.plan, cut_dives, &link_leads, prior_z], e2, z, link_hop, tabbed, &mut sink.lifted, false, Some(arm), rapid_cap);
            if rapid_cap.is_none() && b.at().z > lead_top + 1e-9 {
                guard(b, p, e2, lead_top, p.entry_top(), "the dive onto clipped contour");
                super::super::axial_entry::plunge_contour(b, p, e2, lead_top, p.plunge_feed);
            }
        } else {
            // #4131: the first engagement onto a capped wall dive takes the one
            // engage path, with the stock cap as its material top. The asked
            // entry then ramps from over the cap, or the graze names its
            // stand-in and feeds down from the cap. It never rapids to the
            // scalar entry top, and never changes the entry without a note.
            let capped = rapid_cap.map(|mat| {
                let mut c = p.clone();
                c.links.approach.material_top = Some(mat);
                c
            });
            let p = capped.as_ref().unwrap_or(p);
            // The bore side's entry room is the centre region less the
            // keep-out, never the whole centre: an entry point outside that
            // room grazes at itself, as `emit_band_avoid` does for a ring.
            let eng = Engage { p, center: center_avoid, cert: cert_avoid, plan: &band.plan, m, legal: legal_entry, prior: &band.prior };
            let step = Step {
                arm,
                e2,
                z,
                prev_z: p.clearance_z,
                first: true,
                opened: false,
                inside: inside && center_avoid.contains(e2),
                tabbed,
                lead_top,
                // A piece's first entry is the path's first engagement, from clearance.
                uncut: None,
                rzi: 0,
                shallow: false,
                traverse: None,
                carried_lift: None,
            };
            if let Some(d) = engage_level(b, &eng, &step, &lead, &walk, &mut sink.said, &mut None) {
                if dives.0.to_bits() != z.to_bits() {
                    *dives = (z, Vec::new());
                }
                dives.1.push(vec![d, e2]);
            }
        }
        sink.first_entry = false;
        sink.prev_dropped_out = dropped_out;
        let at = b.at();
        if at.x == e2.x && at.y == e2.y && at.z > z {
            super::super::lead_ext::push_lead_down(b, &lead, at.z, z, lf);
        } else {
            push_segs(b, &lead, z, lf);
        }
        push_segs(b, &walk, z, p.feed);
        push_segs(b, &lead_off, z, p.feed);
        prior_z.push(flatten(e2, &lead));
        prior_z.push(sub);
        prior_z.push(flatten(end, &lead_off));
    }
    Ok(())
}
