//! The stock memory through a turn (#5435): material never comes back. A
//! hole, a wall and a cleared column cut before a side-on turn read the
//! same when the part turns back, though the turned hull filled or moved
//! them.
//! Provenance: our own block fixtures, cut through `simulate`.

use super::super::carried::CarriedStock;
use super::super::cut::SimOp;
use super::tests::{feed, side};
use super::*;

/// The top of the column holding point (`x`, `y`).
fn top_at(b: &Body, x: f64, y: f64) -> f64 {
    let d = &b.dex;
    let k = d.col(crate::geo2d::Point2::new(x, y)).unwrap_or_else(|| panic!("({x}, {y}) is off the lattice"));
    if b.empty_at(k) { f64::NEG_INFINITY } else { d.top_at(k) }
}

/// Material never comes back: a hole drilled before a side-on turn whose
/// read takes the column hull is open again when the part turns back,
/// though the turned hull filled it (it lay across the turned columns).
#[test]
fn a_hole_drilled_before_the_turn_is_open_when_the_part_turns_back() {
    let mut stock = CarriedStock::Column(Body::on_floor(
        Dexel::block(0.0, 0.0, 20.0, 12.0, 10.0, 0.5).expect("block"),
        0.0,
    ));
    // A D4 hole from the top at (10, 6), its floor at z 4.
    let drill = [feed((10.0, 6.0, 12.0), (10.0, 6.0, 4.0))];
    stock.simulate(&[SimOp { moves: &drill, radius: 2.0, ball: false, cone: None, corner: None }]).expect("drill");
    let mut body = stock.into_body().expect("column body");
    assert!(top_at(&body, 10.25, 6.25) <= 4.0 + 1e-9, "the drill missed");
    // No retained cuts: both turns take the column hull.
    body.dex.history = None;
    let back = SideTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]], [0.0; 3]).expect("turn back");
    let turned = CarriedStock::Column(body).carry_through(&CarryTurn::Side(side())).expect("side-on");
    let home = turned.carry_through(&CarryTurn::Side(back)).expect("back").into_body().expect("column body");
    // Inside the hole (a cell clear of its rim) nothing stands over its floor.
    for (x, y) in [(10.25, 6.25), (9.25, 5.25), (10.75, 6.75), (9.25, 6.75), (10.75, 5.25)] {
        let t = top_at(&home, x, y);
        assert!(t <= 4.0 + 1e-9, "the hole is filled at ({x}, {y}): top {t}");
    }
    // Beside it the block stands whole, floor to top.
    for (x, y) in [(3.25, 3.25), (16.75, 9.25), (10.25, 1.25), (5.25, 6.25)] {
        let t = top_at(&home, x, y);
        assert!((t - 10.0).abs() < 1e-9, "the block lost material at ({x}, {y}): top {t}");
    }
    assert!(home.volume() > 20.0 * 12.0 * 10.0 - 4.0 * 4.0 * 6.0 - 1e-6, "more went than the hole: {}", home.volume());
}

/// The turned-back read lays its grid where the kept body's was. A side
/// read centres its slabs on the material, so after an edge is trimmed
/// the turn back lands its columns part of a cell off the drill's; read
/// that way, the cells round a hole's rim held the columns over it full.
#[test]
fn a_hole_stays_open_when_the_turned_read_lands_off_the_drills_cells() {
    let mut stock = CarriedStock::Column(Body::on_floor(
        Dexel::block(0.0, 0.0, 20.0, 12.0, 10.0, 0.5).expect("block"),
        0.0,
    ));
    // The last row of cells (y 11.5 to 12) cut away, then a D3.8 hole at
    // (10, 6) with its floor at z 4.
    let trim = [feed((-2.0, 12.5, -1.0), (22.0, 12.5, -1.0))];
    stock.simulate(&[SimOp { moves: &trim, radius: 1.0, ball: false, cone: None, corner: None }]).expect("trim");
    let drill = [feed((10.0, 6.0, 12.0), (10.0, 6.0, 4.0))];
    stock.simulate(&[SimOp { moves: &drill, radius: 1.9, ball: false, cone: None, corner: None }]).expect("drill");
    let mut body = stock.into_body().expect("column body");
    body.dex.history = None;
    let back = SideTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]], [0.0; 3]).expect("turn back");
    let turned = CarriedStock::Column(body).carry_through(&CarryTurn::Side(side())).expect("side-on");
    // The premise: the turned body's own read back sits off the block's cells.
    let CarriedStock::Column(t) = &turned else { panic!("a column body") };
    let hull = t.column_side(&back).expect("hull back");
    let off = |v: f64| ((v / 0.5) - (v / 0.5).round()).abs() > 0.1;
    assert!(off(hull.dex.x0) || off(hull.dex.y0), "the read back lands on the block's cells: {} {}", hull.dex.x0, hull.dex.y0);
    let home = turned.carry_through(&CarryTurn::Side(back)).expect("back").into_body().expect("column body");
    // Every column a tap's reading would take (centre within the radius,
    // less a cell, plus half a cell's diagonal) is open to the floor.
    let d = &home.dex;
    let reach = 1.9 - d.cell + 0.5 * d.cell * std::f64::consts::SQRT_2;
    let mut read = 0;
    for jy in 0..d.ny {
        for jx in 0..d.nx {
            let c = d.center(jx, jy);
            if (c.x - 10.0).hypot(c.y - 6.0) > reach {
                continue;
            }
            read += 1;
            let k = jx + jy * d.nx;
            let t = if home.empty_at(k) { f64::NEG_INFINITY } else { d.top_at(k) };
            assert!(t <= 4.0 + 1e-9, "the hole is filled at ({}, {}): top {t}", c.x, c.y);
        }
    }
    assert!(read >= 30, "only {read} columns read in the hole");
    for (x, y) in [(3.25, 3.25), (16.75, 9.25), (10.25, 1.25), (5.25, 6.25)] {
        let t = top_at(&home, x, y);
        assert!((t - 10.0).abs() < 1e-9, "the block lost material at ({x}, {y}): top {t}");
    }
}

/// A read laid on a kept body's cells keeps its walls where they are. The
/// read's cells sit an eighth of a cell off the kept body's, with a wall at
/// y = 6 (5 tall below it, 10 above), and each kept column takes the read's
/// column under its centre. Taking the highest of the read's columns its
/// cell overlaps stood the column at y 5.75 at 10: the wall moved into the
/// air by up to a cell, and a shank over it read stock that is not there.
#[test]
fn a_read_laid_on_the_kept_cells_keeps_its_walls_where_they_are() {
    use super::super::carry_exact::Frame;
    let kept = Body::on_floor(Dexel::block(0.0, 0.0, 20.0, 12.0, 10.0, 0.5).expect("kept block"), 0.0);
    let mut read = Body::on_floor(Dexel::block(0.0, -0.125, 20.0, 12.375, 10.0, 0.5).expect("read block"), 0.0);
    read.dex.history = None;
    for jy in 0..read.dex.ny {
        for jx in 0..read.dex.nx {
            if read.dex.center(jx, jy).y < 6.0 {
                read.dex.lower(jx + jy * read.dex.nx, 5.0);
            }
        }
    }
    let out = read.remember(kept.memory_through(Frame::IDENTITY, true));
    let d = &out.dex;
    assert!(d.x0.abs() < 1e-12 && d.y0.abs() < 1e-12, "not laid on the kept cells: {} {}", d.x0, d.y0);
    for jy in 0..d.ny {
        for jx in 0..d.nx {
            let (c, k) = (d.center(jx, jy), jx + jy * d.nx);
            let want = if c.y < 6.0 { 5.0 } else { 10.0 };
            let t = d.top_at(k);
            assert!((t - want).abs() < 1e-9, "the wall moved: the column at ({}, {}) stands {t}, not {want}", c.x, c.y);
        }
    }
}

/// A kept column that holds no material can still carry a top: the
/// last the column store wrote there, its floor above it or none at
/// all. Laid on the kept cells, such a column must not stand higher
/// than the read under its centre, nor at all where the read has none:
/// the checks read tops, and a stale top beside the part reads as a
/// wall the holder meets.
#[test]
fn a_kept_column_that_holds_no_material_stands_no_higher_than_the_read() {
    use super::super::carry_exact::Frame;
    let mut kept = Body::on_floor(Dexel::block(0.0, 0.0, 20.0, 13.0, 10.0, 0.5).expect("kept block"), 0.0);
    let mut read = Body::on_floor(Dexel::block(0.0, 0.0, 20.0, 12.0, 10.0, 0.5).expect("read block"), 0.0);
    read.dex.history = None;
    // The kept body's last row (beyond the read) and its row at y 1.25
    // hold no material: no floor under a top of 10.
    for jy in 0..kept.dex.ny {
        for jx in 0..kept.dex.nx {
            let y = kept.dex.center(jx, jy).y;
            if (y - 12.75).abs() < 1e-9 || (y - 1.25).abs() < 1e-9 {
                kept.floor[jx + jy * kept.dex.nx] = f64::INFINITY;
            }
        }
    }
    // The read stands at 7 along y 1.25, over the kept body's empty row:
    // what the read holds there was gone before the turn.
    for jy in 0..read.dex.ny {
        for jx in 0..read.dex.nx {
            if (read.dex.center(jx, jy).y - 1.25).abs() < 1e-9 {
                read.dex.lower(jx + jy * read.dex.nx, 7.0);
            }
        }
    }
    let out = read.remember(kept.memory_through(Frame::IDENTITY, true));
    let d = &out.dex;
    assert!(d.x0.abs() < 1e-12 && d.y0.abs() < 1e-12, "not laid on the kept cells: {} {}", d.x0, d.y0);
    for jy in 0..d.ny {
        for jx in 0..d.nx {
            let (c, k) = (d.center(jx, jy), jx + jy * d.nx);
            let t = d.top_at(k);
            if c.y > 12.0 || (c.y - 1.25).abs() < 1e-9 {
                assert!(t < -1e9, "the column at ({}, {}) held no material before the turn yet stands {t}", c.x, c.y);
            } else {
                assert!((t - 10.0).abs() < 1e-9, "the column at ({}, {}) stands {t}, not 10", c.x, c.y);
            }
        }
    }
}

#[test]
fn a_column_the_memory_clears_stays_air_when_the_part_is_turned_over() {
    use super::super::carry_exact::Frame;
    let kept = Body::on_floor(Dexel::block(0.0, 0.0, 20.0, 13.0, 10.0, 0.5).expect("kept block"), 0.0);
    let mut read = Body::on_floor(Dexel::block(0.0, 0.0, 20.0, 12.0, 10.0, 0.5).expect("read block"), 0.0);
    read.dex.history = None;
    let out = read.remember(kept.memory_through(Frame::IDENTITY, true));
    // End for end about X: y to 13 - y, z to 10 - z. The kept rows past
    // the read (y 12 to 13) land at y 0 to 1.
    let turn = LatticeTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]], [0.0, 13.0, 10.0])
        .expect("end for end");
    let over = out.carry(&turn).expect("turned over");
    let d = &over.dex;
    for jy in 0..d.ny {
        for jx in 0..d.nx {
            let (c, k) = (d.center(jx, jy), jx + jy * d.nx);
            let t = d.top_at(k);
            if c.y < 1.0 {
                assert!(t < -1e9, "the cleared column at ({}, {}) stands {t} turned over, not air", c.x, c.y);
            } else {
                assert!((t - 10.0).abs() < 1e-9, "the column at ({}, {}) stands {t}, not 10", c.x, c.y);
            }
        }
    }
}
