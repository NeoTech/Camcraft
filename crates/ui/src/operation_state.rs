//! One derived state of an operation (#5488): the state word, the move
//! count, the warning count and whether the post will refuse it. The
//! Properties band and pill, the Browser pill and row, and the status line
//! after a generation all read it, so that they never disagree.
//! Provenance: our own code; no HSMWorks material involved.

use camcraft_app::model;
use camcraft_app::operation::{self, OpStatus};
use flecs_ecs::prelude::{Entity, World};

/// The state word every surface shows (the post gate's own verdict is
/// untouched: this only says what the gate will do).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    /// The tool law refuses the operation (reason in `blocked`).
    Blocked,
    /// No toolpath yet.
    Never,
    /// The toolpath is older than its inputs.
    Stale,
    /// The last generation failed for these inputs (#4480; reason in
    /// `failure`). An old toolpath may stay, but it is not current.
    Failed,
    /// Current, and the post refuses it: a warning that stops the post
    /// (`Warning::blocks_post`) or review notes (#6123: the same predicate
    /// as MCP's "unsafe" / "needs_review", `operation::post_hold`).
    PostRefused,
    /// Current, with advisory warnings only.
    Review,
    /// Current, no warnings.
    UpToDate,
}

/// The one reading of an operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationState {
    pub word: Word,
    /// The tool law's reason, when `word` is `Blocked`.
    pub blocked: Option<String>,
    /// Why the last generation failed, when `word` is `Failed`.
    pub failure: Option<String>,
    /// Moves of the cached toolpath.
    pub moves: usize,
    /// All live warnings (the cached ones plus the first-traverse recheck,
    /// as verify, MCP and the post read them): the one count of every surface.
    pub warnings: usize,
    /// How many of them stop the post.
    pub refusing: usize,
    /// Review notes that hold the post (`needs_review`).
    pub review: usize,
    /// Entry notes of the path (not warnings; they make the word "Review").
    pub notes: usize,
}

impl OperationState {
    /// Read the operation `e` of `w`.
    #[must_use]
    pub fn of(w: &World, e: &Entity) -> Self {
        let (moves, notes) = model::with_toolpath(w, e, |tp| {
            (tp.path.len(), crate::egui_app::approach_page::entry_status_lines(&tp.path.notes).len())
        })
        .unwrap_or((0, 0));
        // #6123: the live hold, the one predicate of MCP, verify and the post.
        let hold = operation::post_hold(w, e);
        let (warnings, refusing, review) = (hold.warnings, hold.blocking, hold.review);
        let blocked = operation::tool_gate::tool_problem_of(w, e);
        let mut failure = None;
        let word = if blocked.is_some() {
            Word::Blocked
        } else {
            match operation::status_of(w, e) {
                OpStatus::Never => Word::Never,
                OpStatus::Stale => Word::Stale,
                OpStatus::Failed => {
                    failure = operation::failure_of(w, e).map(|f| f.message);
                    Word::Failed
                }
                OpStatus::Ok if hold.holds() => Word::PostRefused,
                OpStatus::Ok if warnings > 0 || notes > 0 => Word::Review,
                OpStatus::Ok => Word::UpToDate,
            }
        };
        Self { word, blocked, failure, moves, warnings, refusing, review, notes }
    }

    /// "93 warnings", "1 warning", or empty without any.
    #[must_use]
    pub fn warning_count_text(&self) -> String {
        match self.warnings {
            0 => String::new(),
            1 => "1 warning".to_owned(),
            n => format!("{n} warnings"),
        }
    }

    /// The warning part of the status line after a generation, built from the
    /// fields: "93 warning(s)", or "93 warning(s), 92 stop the post".
    #[must_use]
    pub fn status_warnings_text(&self) -> String {
        let count = format!("{} warning(s)", self.warnings);
        if self.refusing > 0 { format!("{count}, {} stop the post", self.refusing) } else { count }
    }

    /// The one state word of the operation page's status band (#5502):
    /// "Never generated", "Up to date", "Needs regenerate", "Review", "Post
    /// refused", "Failed" or "Blocked".
    #[must_use]
    pub fn headline(&self) -> &'static str {
        match self.word {
            Word::Never => "Never generated",
            Word::UpToDate => "Up to date",
            Word::Stale => "Needs regenerate",
            Word::Review => "Review",
            Word::PostRefused => "Post refused",
            Word::Failed => "Failed",
            Word::Blocked => "Blocked",
        }
    }

    /// The explanation of a refusal: how many of the warnings stop the post.
    #[must_use]
    pub fn refusal_line(&self) -> Option<String> {
        (self.word == Word::PostRefused).then(|| {
            if self.refusing == 0 {
                "it needs review before posting".to_owned()
            } else {
                format!("{} of {} warnings stop the post", self.refusing, self.warnings)
            }
        })
    }
}
