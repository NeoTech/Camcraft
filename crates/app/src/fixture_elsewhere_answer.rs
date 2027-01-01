//! What a yes to the question of a setup covers (#10170): one mark for each fixture that the question names.
//!
//! - **The mark is for the fixture, where it stands, in this setup**: its name, its shape and place, and the
//!   place of the setup ([`place`]). No cut, feed, tool, order, stock, machine or post is in it: they only
//!   decide which fixtures are named, and a fixture with no mark asks.
//! - **What cannot be read is covered for one state only.** The mark of a fixture with no readable shape, or
//!   of a setup whose place is no number, has the stock and the whole program of the setup in it too.
//!
//! Provenance: our own design (the decision of the lead on #10402); no vendor material.

use camcraft_geometry::solidcraft::Sha256;
use flecs_ecs::prelude::World;

use super::Steel;
use crate::cl::lattice;
use crate::geometry::Triangle;
use crate::posting::{part_turn, sections::{Section, Start}, swing_pivot, wcs_context};
use crate::schema::SetupDef;
use crate::{model, setup, setup_wcs_flip};

/// The mark of each fixture for the setup `here`, in the order of `met`. `readable` is for its shape.
pub(super) fn marks(world: &World, here: Option<&str>, met: &[(&Steel, bool)], stock: Option<&[Triangle]>, mine: &[&Section]) -> Vec<String> {
    let place = place(world, here);
    // Read one time, and only where something cannot be read.
    let mut whole: Option<String> = None;
    met.iter()
        .map(|(f, readable)| {
            let mut all = Sha256::new();
            all.update(b"camcraft-fixtures-off-v5");
            text(&mut all, here.unwrap_or_default());
            text(&mut all, &f.name);
            text(&mut all, &shape(model::world_facets(world, &f.entity).as_deref()));
            match &place {
                Some(place) if *readable => text(&mut all, place),
                _ => {
                    all.update(&[1]);
                    text(&mut all, place.as_deref().unwrap_or_default());
                    text(&mut all, whole.get_or_insert_with(|| program(world, stock, mine)));
                }
            }
            all.finish_hex()
        })
        .collect()
}

/// The digest of where the work of a setup stands. None: a number of it cannot be read.
fn place(world: &World, here: Option<&str>) -> Option<String> {
    let mut h = Numbers { digest: Sha256::new(), known: true };
    let (offset, _) = wcs_context(world, here);
    h.digest.update(&offset.to_le_bytes());
    let zero = setup::wcs_entity(world, here).and_then(|e| model::transform_of(world, &e)).unwrap_or_default();
    h.put(&[zero.pos.x, zero.pos.y, zero.pos.z]);
    h.put(&zero.rot);
    h.digest.update(&setup_wcs_flip::of_setup(world, here).map(u8::from));
    h.some(part_turn(world, here).as_ref().map(<[f64; 12]>::as_slice));
    let about = swing_pivot::about(world, here);
    h.some(about.stated.then_some(about.point.as_slice()));
    if let Some(def) = here.and_then(|s| setup::def_of(world, s)) {
        // Each field is named here, so a new one has to be put on one of the two sides.
        let SetupDef {
            part_in_spindle,
            nose_to_axis,
            trunnion_pivot,
            work_datum,
            // Read above, as the post reads them.
            wcs: _,
            work_offset: _,
            part_alignment: _,
            wcs_from_pivot: _,
            // The link and the sheet answers land in the alignment and the zero.
            relative_to: _,
            datum_from: _,
            sheet_job: _,
            // They decide which fixtures are named, and how the program is written.
            stock: _,
            stock_source: _,
            machine: _,
            post: _,
            post_source: _,
            post_options: _,
            post_properties: _,
            workholding_max_rpm: _,
            order: _,
            fixtures_off: _,
        } = def;
        h.some(nose_to_axis.as_ref().map(std::slice::from_ref));
        h.some(trunnion_pivot.as_ref().map(<[f64; 3]>::as_slice));
        text(&mut h.digest, &format!("{work_datum:?} {part_in_spindle:?}"));
    }
    h.known.then(|| h.digest.finish_hex())
}

/// Numbers that go into a digest, and whether each one is a number.
struct Numbers {
    digest: Sha256,
    known: bool,
}

impl Numbers {
    fn put(&mut self, all: &[f64]) {
        for v in all {
            self.known &= v.is_finite();
            put(&mut self.digest, *v);
        }
    }

    fn some(&mut self, all: Option<&[f64]>) {
        self.digest.update(&[u8::from(all.is_some())]);
        self.put(all.unwrap_or_default());
    }
}

/// The digest of the stock and of the program of a setup: its sections in their order, with the clearance
/// height and the place that each one comes from.
fn program(world: &World, stock: Option<&[Triangle]>, mine: &[&Section]) -> String {
    let mut all = Sha256::new();
    text(&mut all, &shape(stock));
    for section in mine {
        let tp = model::toolpath_of(world, &section.entity);
        all.update(&tp.as_ref().map_or(0, crate::schema::Toolpath::path_sig).to_le_bytes());
        all.update(&tp.as_ref().map_or(0, crate::schema::Toolpath::pose_sig).to_le_bytes());
        all.update(&(section.offsets.len() as u64).to_le_bytes());
        section.offsets.iter().flatten().for_each(|v| put(&mut all, *v));
        put(&mut all, section.clearance);
        all.update(&[section.new_tool, section.over, section.at_top].map(u8::from));
        match section.start {
            Start::At(p) => {
                all.update(&[1]);
                [p.x, p.y, p.z].into_iter().for_each(|v| put(&mut all, v));
            }
            Start::Unknown => all.update(&[0]),
            Start::AfterStop => all.update(&[2]),
        }
    }
    all.finish_hex()
}

/// The digest of a solid where it stands.
fn shape(tris: Option<&[Triangle]>) -> String {
    let mut h = Sha256::new();
    for p in tris.unwrap_or_default().iter().flat_map(|t| [t.a, t.b, t.c]) {
        [p.x, p.y, p.z].into_iter().for_each(|v| put(&mut h, v));
    }
    h.finish_hex()
}

/// A text with its length, so two of them never read as one.
fn text(h: &mut Sha256, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

/// One number on the lattice of the paths, so a saved and opened document has the same digest. A zero has no
/// sign.
fn put(h: &mut Sha256, v: f64) {
    h.update(&(lattice(v) + 0.0).to_bits().to_le_bytes());
}
