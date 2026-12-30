//! How the first window appears: the default shows and focuses it; `--no-activate`
//! shows it without taking the focus; `--minimized` opens it minimized, so it
//! covers no other window; `--maximized` opens it maximized to fill the screen.
//! Provenance: our own code over the public winit `WindowAttributes::with_active` /
//! `with_visible` / `with_maximized` and `Window::set_minimized` / `set_maximized`
//! docs; no HSMWorks material.

use winit::window::{Window, WindowAttributes};

use crate::cli_options::StartMode;

/// The window attributes for `mode`. `--no-activate` makes winit show the
/// window with `SW_SHOWNOACTIVATE` on Windows.
pub(super) fn attributes(mode: StartMode, attrs: WindowAttributes) -> WindowAttributes {
    attrs.with_active(!mode.no_activate).with_maximized(mode.maximized && !mode.minimized)
}

/// What happens to a window just created with [`attributes`].
pub(super) fn show(mode: StartMode, window: &Window) {
    if mode.minimized {
        window.set_minimized(true);
    } else {
        if mode.maximized {
            window.set_maximized(true);
        }
        if !mode.no_activate {
            window.focus_window();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_start_activates_and_shows() {
        let a = attributes(StartMode::default(), WindowAttributes::default());
        assert!(a.active && a.visible && !a.maximized);
    }

    #[test]
    fn no_activate_shows_without_the_focus() {
        let mode = StartMode { minimized: false, no_activate: true, maximized: false };
        let a = attributes(mode, WindowAttributes::default());
        assert!(!a.active && a.visible && !a.maximized);
    }

    #[test]
    fn minimized_creates_an_inactive_window() {
        let mode = StartMode { minimized: true, no_activate: true, maximized: false };
        let a = attributes(mode, WindowAttributes::default());
        assert!(!a.active && !a.maximized);
    }

    #[test]
    fn maximized_creates_a_maximized_window() {
        let mode = StartMode { minimized: false, no_activate: false, maximized: true };
        let a = attributes(mode, WindowAttributes::default());
        assert!(a.active && a.visible && a.maximized);

        let inactive = StartMode { minimized: false, no_activate: true, maximized: true };
        let b = attributes(inactive, WindowAttributes::default());
        assert!(!b.active && b.visible && b.maximized);

        let conflict = StartMode { minimized: true, no_activate: true, maximized: true };
        let c = attributes(conflict, WindowAttributes::default());
        assert!(!c.active && !c.maximized);
    }
}
