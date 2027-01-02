//! #9456: what a screen reader gets of the window, in a plain egui context:
//! the role, the name and the state of each control of the top bar, of the
//! ribbon and of the 3D view, of each name of the status bar and of a line
//! of the listing, of a row of the tool list and of its pop-up. Run with
//! `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window.rs and src/window.
//!
//! Provenance: our own tests over our own fixtures.

use camcraft_simview::viewer::load;
use camcraft_simview::window::Window;
use egui::accesskit::Toggled;
use egui::{Pos2, RawInput, Rect, Role};

use super::playback::loaded;
use super::viewer::args;
use super::window_playback::{button, open, open_as};
use super::window_tool_popup::open_tool;
use super::window_tools::{listed, mapped, two};
use super::{program, tmp, tree_mch, TOOLS};

/// What a screen reader gets of a control: its role, its name with each run
/// of spaces as one space, its state, and the longer text that says what it is.
type Node = (Role, String, Option<Toggled>, String);

fn nodes(ctx: &egui::Context, window: &mut Window) -> Vec<Node> {
    ctx.enable_accesskit();
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1100.0, 750.0))), ..Default::default() };
    let mut full = ctx.run_ui(input, |ui| window.draw(ui));
    full.textures_delta.clear();
    let update = full.platform_output.accesskit_update.expect("a tree");
    // A text has its words as its value; each other control has them as its label.
    let name = |n: &egui::accesskit::Node| n.label().or(n.value()).unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    update.nodes.iter().map(|(_, n)| (n.role(), name(n), n.toggled(), n.description().unwrap_or_default().to_owned())).collect()
}

#[test]
fn each_control_of_the_view_and_each_name_of_the_bar_has_a_role_and_a_name() {
    const RESULT: &str = "result: NOT JUDGED (each check that did not run is named in the list) 0 FAIL, 1 NOT JUDGED.";
    const TURN: &str = "Show or hide the findings of the check";
    const SPEED: &str = "Speed of the playback";
    const CUBE: &str = "Click a face to look at it. Drag to turn the eye. The arrow keys turn the eye to the next face, and the Enter key looks at the nearest face.";
    const KEY: &str = "The path shows where the tool goes. It is not a result of the check.";
    let (on, off) = (Some(Toggled::True), Some(Toggled::False));
    let (ctx, mut window) = open(loaded("names-roles.nc", ""));
    let all = nodes(&ctx, &mut window);
    let closed = format!("{RESULT} Show findings");
    for want in [
        // The top bar: the program, and the file with its path.
        (Role::Label, "CamCraft Simulator", None, ""),
        (Role::Label, "part.nc", None, "part.nc"),
        // The ribbon: three switches with their state, a button, the names of
        // the groups, and the key to the lines of the path in words.
        (Role::Button, "Toolpath", on, "Show or hide the path of the tool"),
        (Role::Button, "Machine", on, "Show or hide the machine"),
        (Role::Button, "Findings", off, TURN),
        (Role::Button, "Fit view", None, "Fit the eye to the stock"),
        (Role::Label, "Show", None, ""),
        (Role::Label, "View", None, ""),
        (Role::Label, "Path lines", None, ""),
        (Role::Label, "A whole line of the path is a feed. A dashed line is a rapid.", None, KEY),
        (Role::Image, "3D picture of the stock", None, ""),
        // The view cube names the faces that the eye has, the nearest first.
        (Role::Button, "View cube: the eye looks at Front, Top, Left", None, CUBE),
        (Role::Button, "Play", None, ""),
        (Role::Button, "Step back", None, ""),
        (Role::Button, "Step forward", None, ""),
        // The slider shows no text: its name is the text under the pointer.
        (Role::Slider, "Scrub through the moves", None, "Scrub through the moves"),
        (Role::Button, "x1", off, SPEED),
        (Role::Button, "x4", on, SPEED),
        // The result in full, the counts, and what the button does.
        (Role::Button, closed.as_str(), off, TURN),
        // Each row of the card of the tool says what it is.
        (Role::Label, "X -30.000", None, "Where the tool tip is in G54, in mm."),
        (Role::Label, "Tool T1, 10 mm", None, "The tool of the move at the playhead."),
        (Role::Label, "Feed rapid", None, "The feed of the move at the playhead."),
        // So does each name of the status bar.
        (Role::Label, "mm", None, "The unit of each length that the window shows"),
        (Role::Label, "G54", None, "The work offset of the move at the playhead"),
        (Role::Label, "fanuc.cps", None, "The control: the dialect, or the post that states it"),
        (Role::Label, "vmc-tree.mch", None, "The machine file"),
        // A line of the listing: the tool is at it, and it is not judged.
        (Role::Button, "tool here, line 8 NOT JUDGED G0 X-30. Y0. Z10.", off, ""),
    ] {
        let (role, name, state, about) = want;
        assert!(all.contains(&(role, name.to_owned(), state, about.to_owned())), "{want:?} is not in {all:#?}");
    }
    // With the findings open the button says so, and so does the switch of
    // the ribbon. Each finding is a button.
    button(&ctx, &mut window, "Show findings");
    button(&ctx, &mut window, "Machine");
    button(&ctx, &mut window, "Toolpath");
    let all = nodes(&ctx, &mut window);
    assert!(all.contains(&(Role::Button, format!("{RESULT} Hide findings"), on, TURN.to_owned())), "{all:#?}");
    for (name, state, about) in [("Findings", on, TURN), ("Machine", off, "Show or hide the machine"), ("Toolpath", off, "Show or hide the path of the tool")] {
        assert!(all.contains(&(Role::Button, name.to_owned(), state, about.to_owned())), "{name}: {all:#?}");
    }
    // With the path off there is no key to its lines.
    assert!(!all.iter().any(|(_, name, ..)| name.starts_with("A whole line of the path")), "{all:#?}");
    let first = &window.model().expect("done").findings()[window.drawn_findings().start];
    let (kind, message) = (first.kind.label().trim_end(), first.message.split_whitespace().collect::<Vec<_>>().join(" "));
    let row = |(role, name, state, _): &Node| *role == Role::Button && name.starts_with(kind) && name.ends_with(&message) && *state == off;
    assert!(all.iter().any(row), "a row of {kind} ... {message}: {all:#?}");
}

#[test]
fn a_name_that_is_cut_says_what_it_is_and_the_findings_name_the_file() {
    // The machine file of the tests under a name of 184 characters, and the
    // program in a folder, under a name that the top bar cuts. The file has
    // a name of its own: the tests of the layout write one at the same time.
    let machine_name = "name-of-a-machine-".repeat(10) + ".mch";
    let machine = std::fs::read_to_string(tree_mch()).expect("the machine file");
    let mut a = args(&tmp("names-long.nc", &program("")), TOOLS);
    a.machine = Some(tmp(&machine_name, &machine));
    let file = "a-long-name-of-a-program-".repeat(6) + ".nc";
    let path = format!("/a/folder/of/programs/{file}");
    let (ctx, mut window) = open_as(&path, load(&a).expect("the inputs are good"));
    button(&ctx, &mut window, "Show findings");
    let all = nodes(&ctx, &mut window);
    // egui has a text of its own for a name that it cut: the name in full. A
    // screen reader has the name already, and gets what the name is.
    let about = |ends: &str| all.iter().find(|(role, name, ..)| *role == Role::Label && name.ends_with(ends)).map(|node| node.3.as_str());
    assert_eq!(about(&machine_name), Some("The machine file"), "{all:#?}");
    assert_eq!(about(&file), Some(path.as_str()), "{all:#?}");
    // The card of the findings names the file, not its folders.
    let head = format!("{file} - 0 FAIL, 1 NOT JUDGED");
    assert!(all.iter().any(|(role, name, ..)| *role == Role::Label && *name == head), "{head:?}: {all:#?}");
}

#[test]
fn each_row_of_the_tool_list_and_the_pop_up_of_a_tool_has_a_role_and_a_name() {
    const ROW: &str = "Show the sizes of this tool";
    let (ctx, mut window) = listed(mapped("names-tools.nc", &two(), ""));
    let all = nodes(&ctx, &mut window);
    for name in ["tool of the playhead, T1 10 mm flat", "T2 6 mm flat, not used by the program"] {
        assert!(all.contains(&(Role::Button, name.to_owned(), None, ROW.to_owned())), "{name:?} is not in {all:#?}");
    }
    open_tool(&ctx, &mut window, 2);
    let all = nodes(&ctx, &mut window);
    for (role, name, about) in [
        (Role::Label, "Tool T2", ""),
        (Role::Image, "Side view of tool T2: 6 mm flat", ""),
        (Role::Button, "Close", ""),
        (Role::Label, "6 mm", "The diameter of the cutter."),
        (Role::Label, "not stated, cut as flat", "The end of the cutter. A tool that states no end is cut as a flat end."),
        (Role::Label, "20 mm", "The length of the flutes, from the tip up."),
        (Role::Label, "none stated", "The shank between the flutes and the holder: its diameter and its length."),
        (Role::Label, "40 x 50 mm", "The holder: its largest diameter and its length."),
        (Role::Label, "70 mm", "From the tip to the gauge line. It is known where the flute length and the holder are stated."),
        (Role::Label, "yes", "Whether the tool has an edge at its centre."),
        (Role::Label, "not used", "The lines of the program that move this tool."),
    ] {
        assert!(all.iter().any(|(r, n, _, a)| *r == role && n == name && a == about), "{role:?} {name:?} {about:?} is not in {all:#?}");
    }
}
