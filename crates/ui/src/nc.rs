//! #2221: read-only NC playback in the document's normal simulation view.
//! Provenance: CamCraft's NC runner, native PlayWorker and PostView contracts.
mod cursor;
mod files;
pub(crate) mod flags;
pub(crate) mod job;
mod scene;
mod setup;

pub(crate) use files::{accepts, drop_file, open_bytes, pick};
pub(crate) use setup::{Setup, load_library};

use crate::egui_app::playback_card::tools::OpTool;
use crate::state::{DocumentId, PostView, Sim, State};
use camcraft_app::nc_sim::{self, playback};
use camcraft_app::{
    sim::{OpStarts, Script},
    stock_play::PlaySeed,
};
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct Session {
    pub setup: Option<Setup>,
    pub play: Option<Playback>,
    pub job: job::Job,
}

#[derive(PartialEq, Eq)]
pub(crate) struct Stamp {
    id: DocumentId,
    revision: camcraft_app::commands::Revision,
    version: u64,
    setup: Option<String>,
}

impl Stamp {
    fn of(state: &State) -> Self {
        Self {
            id: state.document_id(),
            revision: state.history.revision(),
            version: state.doc_version,
            setup: camcraft_app::setup::active(&state.world),
        }
    }

    fn current(&self, state: &State) -> bool {
        self.id == state.document_id()
            && self.version == state.doc_version
            && self.revision == state.history.revision()
            && self.setup == camcraft_app::setup::active(&state.world)
    }
}

pub(crate) struct Playback {
    stamp: Stamp,
    pub view: PostView,
    pub ranges: Vec<std::ops::Range<usize>>,
    pub script: Arc<Script>,
    pub report: nc_sim::NcSimReport,
    pub flags: flags::Flags,
    pub judged: bool,
    pub show_models: bool,
    pub turning: bool,
    pub control: String,
    pub frames: Vec<nc_sim::NcFrame>,
    pub rows: Vec<crate::egui_app::issues_card::rows::IssueRow>,
    pub scene: scene::Scene,
    seed: PlaySeed,
    lines: Vec<Option<usize>>,
    pauses: Vec<playback::Pause>,
    /// A finding before the first tool can have a line and no timed move.
    pub pin: Option<(usize, f64)>,
    pub follow: bool,
    pub last_line: Option<usize>,
    cursor: cursor::ArcCursor,
}

pub(crate) fn start(state: &mut State) {
    let Some(mut setup) = state.nc.setup.take() else { return };
    setup.refresh(state);
    if state.nc.job.busy() || !setup.stamp.current(state) || !setup.ready() {
        state.nc.setup = Some(setup);
        return;
    }
    setup.opts.initial_position_known = setup.confirmed;
    if cfg!(not(target_arch = "wasm32")) && state.post_jobs.background {
        job::start(state, setup);
    } else {
        run_here(state, setup, None);
    }
}

fn run_here(state: &mut State, setup: Setup, cause: Option<String>) {
    let Some(program) = &setup.program else { return };
    let _span = crate::frame_cost::span("ui/nc.start");
    let mut result = playback::run(&state.world, program, &setup.opts, camcraft_app::stock_view::DEFAULT_TEXELS);
    if let (Some(why), Ok(data)) = (cause, &mut result) {
        data.report.notes.push(format!("Prepared in the window because {why}."));
    }
    publish(state, setup, result);
}

fn publish(state: &mut State, setup: Setup, result: Result<playback::Playback, String>) {
    let data = match result {
        Ok(data) => data,
        Err(why) => {
            state.fail("Open G-code", "playback refused", why);
            state.nc.setup = Some(setup);
            return;
        }
    };
    let ranges: Vec<_> = setup
        .text
        .lines()
        .map(|line| {
            let offset = line.as_ptr() as usize - setup.text.as_ptr() as usize;
            offset..offset + line.len()
        })
        .collect();
    let mut line_pos = vec![None; ranges.len()];
    for (seg, &line) in data.script.segs.iter().zip(&data.lines) {
        if let Some(index) = line.and_then(|l| l.checked_sub(1))
            && let Some(p) = line_pos.get_mut(index)
        {
            *p = Some([seg.to.x, seg.to.y, seg.to.z]);
        }
    }
    let scene = scene::Scene::new(state, &setup, &data);
    let card_tools = data
        .stations
        .iter()
        .map(|&number| {
            data.tools
                .get(number)
                .map(|t| OpTool { number: Some(number), name: t.name.trim_start_matches(&format!("T{number} · ")).to_owned() })
        })
        .collect();
    let starts = Arc::new(OpStarts::of(&data.script));
    let view = PostView {
        path: setup.path,
        program: setup.text,
        line_pos,
        open: true,
        line: 0,
        blocks: Vec::new(),
        trace: false,
        not_judged: None,
    };
    let turning = setup.inputs.dialect.ends_with("-lathe");
    let control =
        playback::controls().find(|(id, _)| *id == setup.inputs.dialect).map_or(setup.inputs.dialect, |(_, name)| name.into());
    let rows = crate::egui_app::issues_card::nc_rows::of(&data.report);
    let script = Arc::new(data.script);
    stop(state);
    clear_stock(state);
    state.program_sim = None;
    state.sim_readout_cache.tools.bind_nc(&script, &starts, card_tools);
    state.sim_op_starts = Some((Arc::downgrade(&script), starts));
    state.sim_script_cache = Some((state.doc_version, Arc::clone(&script)));
    state.sim = Some(Sim::new());
    state.clear_reason("Open G-code");
    let moves = data.seed.index().total();
    let noun = if moves == 1 { "move" } else { "moves" };
    *state.status = format!("{control} · {moves} {noun} · Issues · {}", rows.len());
    state.nc.play = Some(Playback {
        flags: flags::Flags::new(&data.report.findings, &data.lines, &script),
        stamp: setup.stamp,
        script,
        view,
        ranges,
        rows,
        scene,
        turning,
        control,
        lines: data.lines,
        report: data.report,
        seed: data.seed,
        frames: data.frames,
        judged: false,
        show_models: false,
        pin: None,
        follow: true,
        last_line: None,
        pauses: data.pauses,
        cursor: cursor::ArcCursor::default(),
    });
}

const STALE: &str = "Setup changed. Open the NC file again to check its inputs.";

/// End stale work before either the transport or the renderer can read it.
pub(crate) fn validate(state: &mut State) {
    if state.nc.setup.as_ref().is_some_and(|s| !s.stamp.current(state)) {
        state.nc.setup = None;
        state.clear_reason("Open G-code");
        *state.status = STALE.into();
    }
    if let Some(play) = &state.nc.play
        && (state.sim.is_none() || !play.stamp.current(state))
    {
        stop(state);
    }
}

fn clear_stock(state: &mut State) {
    state.inspect.clock = Default::default();
    state.field_play = None;
    state.field_view = None;
    state.field_mode = None;
    state.layer_play.on = false;
}

/// A new transport command supersedes a pending check even when it
/// changes no document data, e.g. Simulate from here on a current path.
pub(crate) fn cancel_preparation(state: &mut State) {
    if state.nc.job.preparing() {
        state.nc.job.cancel();
        *state.status = "NC preparation cancelled".into();
    }
}

pub(crate) fn stop(state: &mut State) {
    cancel_preparation(state);
    state.sim = None;
    state.inspect = Default::default();
    if state.nc.play.take().is_some() {
        clear_stock(state);
        state.sim_script_cache = None;
        state.sim_op_starts = None;
        *state.status = "NC playback stopped".into();
    }
}

pub(crate) fn toggle_deviate(state: &mut State) {
    let Some(play) = &mut state.nc.play else { return };
    let Some(dev) = &play.report.deviation else {
        *state.status = "No target model · deviation not judged".into();
        return;
    };
    play.judged = !play.judged;
    *state.status = if play.judged {
        format!("NC file · maximum gouge {:.3} mm · tolerance {:.3} mm", dev.max_gouge, play.report.tol)
    } else {
        "NC deviation off".into()
    };
    clear_stock(state);
}

/// Start the ordinary stock worker before the shared playhead code runs.
/// A refused NC seed must never fall back to document operations.
pub(crate) fn ensure_worker(state: &mut State) -> Result<(), String> {
    if state.field_play.is_none()
        && let Some(play) = &state.nc.play
    {
        let seed = play.seed.clone();
        let seed = if play.judged { seed } else { seed.without_target() };
        state.field_play = Some(crate::play_layer::spawn(state, seed)?);
    }
    Ok(())
}

impl Playback {
    /// The uncut blank or finished CAD can cover a groove or gouge.
    /// Only mask solids while a stock picture is actually available.
    pub(crate) fn stock_only(&self, state: &State) -> bool {
        !self.show_models
            && matches!(state.field_view, Some(Ok(_)))
            && !state.active_stock_hidden()
            && !state.display.is_wireframe()
    }

    /// Invert the same signed, translated frame that placed this section.
    /// A lathe program can change diameter mode within the file, so always
    /// name the physical X radius here.
    pub fn readout(&self, time: f64) -> String {
        let f = self.script.at(time);
        let Some(frame) = f.op.and_then(|i| self.frames.get(i)) else { return String::new() };
        let mut p = [f.pos.x, f.pos.y, f.pos.z];
        for (i, v) in p.iter_mut().enumerate() {
            *v = (*v - frame.origin[i]) * frame.sign[i];
        }
        let [x, y, z] = p;
        let position =
            if self.turning { format!("X radius {x:.3}  Z {z:.3} mm") } else { format!("X {x:.3}  Y {y:.3}  Z {z:.3} mm") };
        match self.line(time) {
            Some(line) if self.pause_line(time) == Some(line) => format!("Line {line} · Dwell · {position} · {}", self.control),
            Some(line) if self.lines.get(self.index(time).unwrap_or(0)) == Some(&Some(line)) => {
                format!("Line {line} · {position} · {}", self.control)
            }
            Some(line) => format!("Line {line} · no timed move · {}", self.control),
            None => format!("Playback link · {} · no source line", self.control),
        }
    }

    fn index(&self, time: f64) -> Option<usize> {
        let last = self.lines.len().checked_sub(1)?;
        if time <= 0.0 {
            return Some(0);
        }
        Some(self.script.cum.partition_point(|&end| end <= time).min(last))
    }

    fn pause_line(&self, time: f64) -> Option<usize> {
        let i = self.pauses.partition_point(|d| d.end <= time);
        self.pauses.get(i).filter(|d| d.start <= time).map(|d| d.line)
    }

    /// Original one-based program line under the playhead.
    pub fn line(&self, time: f64) -> Option<usize> {
        if let Some((line, at)) = self.pin
            && at == time
        {
            return Some(line);
        }
        self.pause_line(time).or_else(|| self.lines.get(self.index(time)?).copied().flatten())
    }

    /// Selecting an untimed note holds the clock on a different move.
    /// The old move must not be attributed to that selected line.
    pub(crate) fn pinned_off_move(&self, time: f64) -> bool {
        self.pin.is_some_and(|(line, at)| {
            time == at && self.index(time).and_then(|i| self.lines.get(i)).copied().flatten() != Some(line)
        })
    }

    pub fn segment(&self, time: f64) -> Option<([f64; 3], [f64; 3])> {
        let i = self.index(time)?;
        if !self.view.open || self.lines.get(i).copied().flatten()? != self.line(time)? {
            return None;
        }
        let s = self.script.segs.get(i)?;
        Some(([s.from.x, s.from.y, s.from.z], [s.to.x, s.to.y, s.to.z]))
    }
}

/// Pause on the first recorded move of this block. Skip untimed connectors.
/// Non-motion findings show their source line without inventing a move.
pub(crate) fn jump(state: &mut State, line: usize) {
    let held = crate::play_precalc::holds_playhead(state);
    jump_with_hold(state, line, held);
}

// Exercise the held path without racing a background calculation.
#[cfg(test)]
pub(crate) fn jump_while_held(state: &mut State, line: usize) {
    jump_with_hold(state, line, true);
}

fn jump_with_hold(state: &mut State, line: usize, held: bool) {
    let (Some(play), Some(sim)) = (&mut state.nc.play, &mut state.sim) else { return };
    let Some(row) = line.checked_sub(1).filter(|i| *i < play.view.line_pos.len()) else { return };
    let at = if let Some(t) = play.flags.timed_start(line) {
        Some(t)
    } else if let Some(i) = play.lines.iter().position(|l| *l == Some(line)) {
        Some(i.checked_sub(1).and_then(|n| play.script.cum.get(n)).copied().unwrap_or(0.0))
    } else {
        play.pauses.iter().find(|d| d.line == line).map(|d| d.start)
    };
    // The listing and Issues share this seek. Leave even the pin and
    // play state intact on refusal. Untimed notes can still be read.
    if held && at.is_some() {
        *state.status = format!("Stock calculation blocked the jump to line {line}. Try again when ready.");
        return;
    }
    sim.playing = false;
    sim.t = at.unwrap_or(sim.t);
    play.pin = Some((line, sim.t));
    play.follow = true;
    play.last_line = None;
    play.view.open = true;
    play.view.line = row;
}
