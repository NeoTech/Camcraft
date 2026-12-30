//! The viewport's orientation frame (#1993): which world axis the orbit
//! camera keeps "up", initially chosen from the mounted machine's kind.
//! Provenance: ISO 841 / RS-274 axis naming (on a lathe Z is the spindle
//! axis and X the cross-slide, radial from the spindle centre line); the
//! frame, its names and the home views are our own design.
//!
//! The law: a display rotation only. The world, the WCS, every toolpath
//! and the posted program keep the right-handed program frame; the camera
//! orbits in a local frame and maps its eye and basis back to the world
//! through one proper rotation, so draw, pick, pan, dolly and the view
//! cube all read one basis by construction.

use crate::state::State;

/// #7556: the true isometric view from the front-right-top corner: 45 degrees
/// toward +X and -Y, and the pitch atan(1/sqrt 2) at which the three axes
/// draw equally short. Isometric projection is textbook geometry.
pub const ISO_YAW: f64 = -std::f64::consts::FRAC_PI_4;
pub const ISO_PITCH: f64 = 0.615_479_708_670_387_3;

/// The camera's orbit frame. `Mill` is the identity (world Z up);
/// `Lathe` puts the spindle axis (world Z) across the screen and the
/// cross-slide (world X) up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewFrame {
    /// World Z is up on the screen: the milling convention.
    #[default]
    Mill,
    /// World X (the cross-slide) is up on the screen, and the home view
    /// shows world +Z (the spindle axis, away from the chuck) to the
    /// right. Local axes: x = -Z, y = +Y, z = +X (a proper rotation).
    Lathe,
    /// Generated turning paths on a +Z spindle approach from +Y
    /// (turning::Frame::about uses Z cross X). Show that radius up and
    /// +Z to the right. Imported lathe NC still uses the X radius.
    HorizontalMillTurn,
}

impl ViewFrame {
    /// The initial frame. A mill-turn machine keeps its milling default
    /// (#2019) unless the operator chooses a horizontal spindle.
    #[must_use]
    pub fn for_kind(kind: camcraft_app::machine::Kind) -> ViewFrame {
        match kind {
            camcraft_app::machine::Kind::Lathe => ViewFrame::Lathe,
            _ => ViewFrame::Mill,
        }
    }

    /// The frame of the machine the active setup mounts.
    #[must_use]
    pub fn of(state: &State) -> ViewFrame {
        if state.nc.play.as_ref().is_some_and(|p| p.turning) {
            return ViewFrame::Lathe;
        }
        let kind = camcraft_app::machine::kind_of(&state.world);
        if state.cam.frame == Self::HorizontalMillTurn
            && (kind == camcraft_app::machine::Kind::MillTurn || Self::generated_lathe(state, kind))
        {
            return Self::HorizontalMillTurn;
        }
        ViewFrame::for_kind(kind)
    }

    // Only an explicit stock view uses the generated path's +Y meridian
    // on a pure lathe. Keep its usual X-up home and imported NC frame.
    fn generated_lathe(state: &State, kind: camcraft_app::machine::Kind) -> bool {
        kind == camcraft_app::machine::Kind::Lathe && state.sim.is_some() && state.nc.play.is_none()
    }

    /// Imported lathe NC owns its frame until playback stops.
    pub(crate) fn spindle_choice(state: &State) -> bool {
        state.nc.play.as_ref().is_none_or(|p| !p.turning)
            && camcraft_app::machine::kind_of(&state.world) == camcraft_app::machine::Kind::MillTurn
    }

    /// A local (orbit-frame) vector in world coordinates.
    #[must_use]
    pub fn to_world(self, v: (f64, f64, f64)) -> (f64, f64, f64) {
        match self {
            ViewFrame::Mill => v,
            // world = x * (-Z) + y * (+Y) + z * (+X)
            ViewFrame::Lathe => (v.2, v.1, -v.0),
            ViewFrame::HorizontalMillTurn => (-v.1, v.2, -v.0),
        }
    }

    /// A world vector in local (orbit-frame) coordinates: the inverse
    /// (the transpose) of [`ViewFrame::to_world`].
    #[must_use]
    pub fn to_local(self, v: (f64, f64, f64)) -> (f64, f64, f64) {
        match self {
            ViewFrame::Mill => v,
            ViewFrame::Lathe => (-v.2, v.1, v.0),
            ViewFrame::HorizontalMillTurn => (-v.2, -v.0, v.1),
        }
    }

    /// The (yaw, pitch) a camera takes when it enters this frame: the
    /// house isometric for a mill; for a lathe the front view, a little
    /// raised toward +X, with the spindle axis left to right.
    #[must_use]
    pub fn home(self) -> (f64, f64) {
        match self {
            ViewFrame::Mill => (ISO_YAW, ISO_PITCH),
            ViewFrame::Lathe | ViewFrame::HorizontalMillTurn => (std::f64::consts::FRAC_PI_2, 0.35),
        }
    }
}

/// Keep the camera in the frame of the mounted machine. Runs once per
/// frame before the viewport reads the camera; a change of frame (a
/// lathe mounted, or a mill again) takes that frame's home view.
pub(crate) fn sync(state: &mut State) {
    let want = ViewFrame::of(state);
    if state.cam.frame != want {
        state.cam = state.cam.with_frame(want);
    }
}

/// Frame the stock and leave half a diameter of room behind the jaws.
/// The oblique sight line exposes the front and OD simultaneously. This
/// changes only the camera, preserving the user's perspective choice.
pub(crate) fn frame_stock(state: &mut State) -> bool {
    use camcraft_app::{model, setup};
    use crate::viewport::Camera;
    let here = setup::active(&state.world);
    let Some(b) = model::stock_world_aabb_for(&state.world, here.as_deref()) else {
        return false;
    };
    let d = (b.max.x - b.min.x).max(b.max.y - b.min.y);
    let len = b.max.z - b.min.z;
    if !b.min.is_finite() || !b.max.is_finite() || !(0.0..=1e7).contains(&d.max(len)) || d <= 0. || len <= 0. {
        return false;
    }
    let fit = state.inspect.fit.get(&state.world);
    let radius = fit.map_or(len * 0.68, |f| f.projection * 0.75).max(d * 0.90);
    let z = fit.map_or_else(|| b.min.z.midpoint(b.max.z), |f| f.jaw_front_z.midpoint(f.stock_front_z) - d * 0.25);
    let center = [b.min.x.midpoint(b.max.x), b.min.y.midpoint(b.max.y), z];
    let generated = ViewFrame::generated_lathe(state, camcraft_app::machine::kind_of(&state.world));
    let (frame, direction) = if generated || ViewFrame::spindle_choice(state) {
        (ViewFrame::HorizontalMillTurn, [-1.58, 0.41, 1.14])
    } else {
        (ViewFrame::Lathe, [0.41, 1.58, 1.14])
    };
    state.cam = Camera {
        projection: state.cam.projection,
        ..Camera::frame(center, radius).with_frame(frame).toward(direction)
    };
    true
}

/// Which of the world gizmo's axes (X, Y, Z) the viewport draws (#2019).
/// A mill, and any kind that is neither lathe nor mill-turn, shows all
/// three. A lathe shows Z and X, and Y only when its machine file states
/// a linear Y axis. A mill-turn keeps the milling frame and hides Y only
/// when its file states axes and none is a linear Y (an unstated list
/// hides nothing: the unstated-limit law). Display only: the WCS, the
/// toolpaths and the posted program do not read this.
#[must_use]
pub fn axes_shown(state: &State) -> [bool; 3] {
    let kind = camcraft_app::machine::kind_of(&state.world);
    let machine = camcraft_app::machine::of(&state.world).1;
    let axes = machine.as_ref().map(|m| m.axes.as_slice()).unwrap_or(&[]);
    let has_y = axes.iter().any(|a| !a.rotary && a.name.eq_ignore_ascii_case("Y"));
    shown_for(kind, has_y, axes.is_empty())
}

/// [`axes_shown`] over plain values, for the unit tests.
#[must_use]
pub(crate) fn shown_for(kind: camcraft_app::machine::Kind, has_y: bool, axes_unstated: bool) -> [bool; 3] {
    use camcraft_app::machine::Kind;
    let y = match kind {
        Kind::Lathe => has_y,
        Kind::MillTurn => has_y || axes_unstated,
        _ => true,
    };
    [true, y, true]
}
