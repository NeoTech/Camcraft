//! What the window reads out at the playhead (#9456): where the tool tip is
//! in the work offset of the move, and the tool, the feed and the work
//! offset of the move. Each length is in mm, also for a program in inches.
//! It names them; no check judges them.
//! Provenance: our own model over `play_seed` and the sim crate's moves.

use std::sync::Arc;

use camcraft_sim::cl::MoveKind;

use super::Playback;

/// What the program says of a played move besides its path.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    /// The T number of the tool.
    pub tool: u32,
    /// The work offset, as the program names it (`G54`).
    pub offset: String,
    /// Where the zero of that offset is in the frame of the stock: the seed
    /// moved the path by this much.
    pub shift: [f64; 3],
}

/// How the tool goes along a move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    Rapid,
    /// A feed move, with its feed in mm/min where the move states one.
    Feed(Option<f64>),
}

/// The playhead in the work offset of its move.
#[derive(Clone, Debug, PartialEq)]
pub struct Readout {
    /// The tool tip in the work offset of the move, in mm: the X, Y and Z
    /// that a program in mm states.
    pub tip: [f64; 3],
    /// The A index of the part in degrees; 0 when it is not turned.
    pub index_a: f64,
    /// The T number of the tool.
    pub tool: u32,
    /// The diameter of the tool in mm, and whether it is a ball.
    pub diameter: f64,
    pub ball: bool,
    /// The work offset of the move, as the program names it.
    pub offset: String,
    /// How the tool goes along the move; `None` at the end of the program.
    pub motion: Option<Motion>,
}

impl Playback {
    /// What the program says of move `at`, or of the last move at the end.
    fn said(&self, at: usize) -> Option<&Arc<Said>> {
        self.said.get(at).or(self.said.last())
    }

    /// The work offset of the move at the playhead, as the program names it.
    #[must_use]
    pub fn offset(&self) -> Option<&str> {
        self.said(self.transport.at()).map(|s| s.offset.as_str())
    }

    /// The T number of the tool of the move at the playhead.
    #[must_use]
    pub fn tool(&self) -> Option<u32> {
        self.said(self.transport.at()).map(|s| s.tool)
    }

    /// The readout at the playhead; `None` for a program with no move.
    #[must_use]
    pub fn readout(&self) -> Option<Readout> {
        let (at, frac) = (self.transport.at(), self.transport.frac());
        let tool = self.tool_at(at, frac)?;
        let said = self.said(at)?;
        let motion = self.moves.get(at).map(|(mv, ..)| match mv.kind {
            MoveKind::Rapid => Motion::Rapid,
            MoveKind::Feed | MoveKind::Plunge => Motion::Feed(mv.feed),
        });
        Some(Readout {
            tip: [tool.tip.x - said.shift[0], tool.tip.y - said.shift[1], tool.tip.z - said.shift[2]],
            index_a: self.index_a(at),
            tool: said.tool,
            diameter: 2.0 * tool.radius,
            ball: tool.ball,
            offset: said.offset.clone(),
            motion,
        })
    }
}
