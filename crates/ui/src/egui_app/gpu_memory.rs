//! What a start remembers about the graphics backends (#8396): a backend
//! that lost the graphics device is tried last at later starts, and the
//! choice of the Settings window is tried first. `--gpu-backend` and
//! `CAMCRAFT_GPU_BACKEND` win over both. The lost backends stand in their
//! own small file beside `prefs.json`, one name on each line: the wgpu
//! callback that sees the loss runs outside the window's state.
//!
//! Provenance: our own rule, from issue #8396 (points 2 and 3).

use std::path::{Path, PathBuf};

use egui_wgpu::wgpu::{Backend, Backends};

use super::gpu::{self, GpuPick};

const FILE_NAME: &str = "gpu-lost.txt";

/// The file of lost backends that belongs to the preferences file `prefs`.
pub(crate) fn beside(prefs: &Path) -> PathBuf {
    prefs.with_file_name(FILE_NAME)
}

/// The backends that lost the device. No file, and a line that names no
/// backend, count as nothing.
pub(crate) fn load(path: &Path) -> Vec<Backend> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut lost = Vec::new();
    for b in text.lines().filter_map(|l| gpu::parse_backend(l).ok()) {
        if !lost.contains(&b) {
            lost.push(b);
        }
    }
    lost
}

/// Keep `backend` as lost. A file that cannot be written is only logged: the
/// next start then tries the same backend again.
pub(crate) fn record(path: &Path, backend: Backend) {
    let mut lost = load(path);
    if lost.contains(&backend) {
        return;
    }
    lost.push(backend);
    let text: String = lost.iter().map(|&b| format!("{}\n", gpu::backend_name(b))).collect();
    if let Err(err) = camcraft_app::machine::store::write_atomic(path, &text) {
        diag_warn!("gpu: the lost device could not be kept ({err})");
    }
}

/// Forget each lost backend: the person made a new choice, or asked to try
/// them again.
pub(crate) fn forget(path: &Path) {
    if let Err(err) = std::fs::remove_file(path)
        && err.kind() != std::io::ErrorKind::NotFound
    {
        diag_warn!("gpu: the record of a lost device could not be removed ({err})");
    }
}

/// The (label, backends) pairs of this start. `asked` is the pick of the
/// flag or the environment; `choice` is the Settings value.
pub(crate) fn plan(asked: &GpuPick, choice: Option<&str>, lost: &[Backend]) -> Vec<(&'static str, Backends)> {
    if *asked != GpuPick::Auto {
        return gpu::attempts(asked);
    }
    let chosen = choice.and_then(|c| gpu::parse_backend(c).ok()).map_or(GpuPick::Auto, GpuPick::Prefer);
    gpu::attempts_after_loss(&chosen, lost)
}

/// The one line that tells the person about a lost backend.
pub(crate) fn note(asked: &GpuPick, lost: &[Backend]) -> Option<String> {
    if *asked != GpuPick::Auto || lost.is_empty() {
        return None;
    }
    let names: Vec<&str> = lost.iter().map(|&b| gpu::backend_name(b)).collect();
    Some(format!(
        "The graphics device was lost with {}, which is now tried last. To try again, see Settings, Graphics device.",
        names.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh folder for one test.
    fn file(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("camcraft-gpu-lost-{tag}-{}", std::process::id()));
        let path = beside(&dir.join("prefs.json"));
        forget(&path);
        path
    }

    /// #8396: a loss that is kept moves the next start to another backend.
    #[test]
    fn a_recorded_loss_moves_the_next_start_to_another_backend() {
        let path = file("next");
        assert_eq!(load(&path), Vec::new());
        record(&path, Backend::Dx12);
        record(&path, Backend::Dx12);
        let lost = load(&path);
        assert_eq!(lost, [Backend::Dx12]);
        let first = plan(&GpuPick::Auto, None, &lost)[0].1;
        assert!(!first.contains(Backends::DX12) && first.contains(Backends::VULKAN), "{first:?}");
        assert!(note(&GpuPick::Auto, &lost).is_some_and(|n| n.contains("dx12")));
        forget(&path);
        assert_eq!(load(&path), Vec::new());
    }

    /// The flag wins over the record and the choice; the choice wins over
    /// the automatic order until its own backend loses the device.
    #[test]
    fn the_flag_wins_and_a_lost_choice_goes_last() {
        let flag = GpuPick::Prefer(Backend::Dx12);
        let lost = [Backend::Dx12];
        assert_eq!(plan(&flag, Some("vulkan"), &lost), gpu::attempts(&flag));
        assert_eq!(note(&flag, &lost), None);
        assert_eq!(plan(&GpuPick::Auto, Some("vulkan"), &[])[0].1, Backends::VULKAN);
        assert_eq!(plan(&GpuPick::Auto, Some("vulkan"), &lost)[0].1, Backends::VULKAN, "a choice that is not lost");
        assert_eq!(plan(&GpuPick::Auto, Some("gl"), &lost)[0].1, Backends::GL);
        let auto = plan(&GpuPick::Auto, None, &lost);
        assert_eq!(auto[0].1, Backends::PRIMARY - Backends::DX12, "the primary ones before GL");
        assert_eq!(auto[1].1, Backends::all() - Backends::DX12);
        let chosen_lost = plan(&GpuPick::Auto, Some("dx12"), &lost);
        assert_eq!(chosen_lost.last().map(|a| a.1), Some(Backends::DX12), "{chosen_lost:?}");
        assert_eq!(plan(&GpuPick::Auto, Some("nonsense"), &[]), gpu::attempts(&GpuPick::Auto));
    }
}
