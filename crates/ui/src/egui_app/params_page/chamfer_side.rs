//! The state word of the 2D Chamfer page's Auto side (split from `params_page.rs`, **400-line files**).
//! Provenance: our own page code; no vendor material.

/// #6176: the 2D Chamfer page shows a state word only for its Auto side;
/// the reason of a refused side goes to the Issues card through the
/// generation's own refusal. `None` covers a pick Generate refuses (an
/// undecided or mixed side) and one with no ring to read yet.
pub(super) fn chamfer_side_word(resolved: Option<bool>) -> &'static str {
    match resolved {
        Some(true) => "Auto -> Inside",
        Some(false) => "Auto -> Outside",
        None => "Auto -> undecided",
    }
}

#[cfg(test)]
mod chamfer_side_word_tests {
    /// Three state words, no reason sentence, and never the promise that
    /// Generate picks a side when it would refuse.
    #[test]
    fn the_chamfer_side_note_is_a_state_word() {
        assert_eq!(super::chamfer_side_word(Some(true)), "Auto -> Inside");
        assert_eq!(super::chamfer_side_word(Some(false)), "Auto -> Outside");
        assert_eq!(super::chamfer_side_word(None), "Auto -> undecided");
        for w in [Some(true), Some(false), None].map(super::chamfer_side_word) {
            assert!(!w.contains(':') && !w.contains("generate") && !w.contains('.'), "{w}");
        }
    }
}
