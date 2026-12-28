//! The setup that the user works in is the active one: a click on a setup, on one of its
//! operations or on a pause, as view state. The five jobs that broke in a first version
//! of it, each with clicks: a pick, an agent, a paste, an undo and the clock of the
//! simulation. And what a look does not change: the project, its age and its undo steps.
//! Gate map: covers ui::state_active_setup, ui::state_subject, ui::state_paste,
//! ui::state_history, ui::mcp_host and ui::egui_app::shell::simulation.
//! Provenance: our own tests; no vendor material.

use camcraft_app::commands::SetSetupMachine;
use camcraft_app::machine::library;
use camcraft_app::mcp::{Inbox, Request};
use camcraft_app::operation::AfterOperation;
use camcraft_app::{posting, setup, sim};
use serde_json::{Value, json};

use super::super::*;
use super::rows::{H, active, click, marked, row, st, there, window};
use crate::egui_app::browser_tree::Leaf;
use crate::egui_app::panes::{Cmd, run_cmd};
use crate::state::{EntryVerb, SetupPage, Sim};

/// `window`, with a copy of Contour1 and a pause after it in Setup2. Setup1 is active,
/// and Contour1 is open.
fn job() -> H {
    let mut h = window();
    let s = st(&mut h);
    s.copy_operation("Contour1");
    s.paste_operation_into(Some("Setup2"));
    s.settle();
    s.run(CommandKind::ProgramEntry(EntryVerb::Add { action: AfterOperation::ProgramStop, after: Some("Contour1 Copy".into()) }));
    s.operation_clipboard = None;
    s.set_browser_open(true);
    h.run_steps(4);
    look(&mut h, "Contour1");
    assert_eq!(state_of(&h), (Some("Setup1".into()), UiTarget::Operation("Contour1".into())), "the input state");
    let of = |n: &str| h.state().state.setup_of(n);
    assert_eq!((of("Contour1"), of("Contour1 Copy"), of(&pause(&h))), (Some("Setup1".into()), Some("Setup2".into()), Some("Setup2".into())), "the input state");
    h
}

/// A click on the Browser row of an operation or a pause.
fn look(h: &mut H, name: &str) {
    let at = row(h, name);
    // The two pauses have the same words: the second one stands under Setup2.
    let nth = usize::from(name != "Contour1" && name != "Contour1 Copy" && h.state().state.setup_of(name).as_deref() == Some("Setup2"));
    click(h, &at, nth);
}

/// The pause of Setup2.
fn pause(h: &H) -> String {
    let s = &h.state().state;
    let all = camcraft_app::program_entry::sequence(&s.world);
    all.into_iter().find(|(n, e)| camcraft_app::program_entry::is_entry(&s.world, e) && s.setup_of(n).as_deref() == Some("Setup2")).map(|(n, _)| n).expect("a pause")
}

fn state_of(h: &H) -> (Option<String>, UiTarget) {
    (active(h), h.state().state.pane_target())
}

fn page(setup: &str) -> UiTarget {
    UiTarget::SetupNode(setup.into(), SetupPage::Settings)
}

fn stored(h: &H, name: &str) -> String {
    let w = &h.state().state.world;
    let op = model::operation_of(w, &model::find_by_name(w, name).expect("there")).expect("an operation");
    format!("{:?} {:?}", op.src, op.params)
}

#[test]
fn a_look_makes_its_setup_active_and_changes_nothing_else() {
    let mut h = job();
    let s = st(&mut h);
    s.history.mark_clean();
    let steps = (s.history.top_id(), s.history.done_len());
    let age = s.document_version();
    let pause = pause(&h);
    let setup_row = |h: &mut H| click(h, "Browser: Setup2", 0);
    type Look<'a> = (&'a str, Box<dyn Fn(&mut H)>, UiTarget);
    let looks: [Look; 4] = [
        ("operation", Box::new(|h| look(h, "Contour1 Copy")), UiTarget::Operation("Contour1 Copy".into())),
        ("pause", Box::new(move |h| look(h, &pause)), page("Setup2")),
        ("setup", Box::new(setup_row), page("Setup2")),
        ("stock", Box::new(|h| click(h, "Browser: Stock", 1)), UiTarget::Stock),
    ];
    for (what, go, opens) in looks {
        go(&mut h);
        assert_eq!(state_of(&h), (Some("Setup2".into()), opens), "{what}: {}", *h.state().state.status);
        assert!(h.state().state.status.starts_with("Setup2 is active \u{b7} "), "{what}: {}", *h.state().state.status);
        let chip = panes::status_chips::texts(&h.state().state)[1].0.clone();
        assert!(chip.starts_with("Setup2 \u{b7} "), "{what}: {chip}");
        look(&mut h, "Contour1");
        assert_eq!(state_of(&h), (Some("Setup1".into()), UiTarget::Operation("Contour1".into())), "{what}: and back");
    }
    let s = &h.state().state;
    assert_eq!((s.history.top_id(), s.history.done_len()), steps, "no undo step");
    assert!(!s.history.is_dirty(), "nothing to save");
    assert_eq!(s.document_version(), age, "the project is as old as before");
}

/// The radio: the page of an operation of the other setup does not stay open over it.
#[test]
fn the_radio_leaves_the_operation_of_the_other_setup() {
    let mut h = job();
    crate::egui_app::browser_pane::focus(st(&mut h), "Setup2");
    h.run_steps(4);
    assert_eq!(state_of(&h), (Some("Setup2".into()), page("Setup2")));
    assert_eq!((h.state().state.open_operation(), h.state().state.selected_names()), (None, Vec::new()));
    assert_eq!(marked(&h), ["Setup2"]);
}

/// Where the corner of the stock of the active setup is on the screen.
fn corner(h: &H) -> egui::Pos2 {
    let s = &h.state().state;
    let b = model::stock_world_aabb_for(&s.world, active(h).as_deref()).expect("a stock");
    let ([x0, y0], [x1, y1]) = s.viewport_rect;
    let (w, d) = (x1 - x0, y1 - y0);
    let uv = interact::project_uv(&s.cam.mvp(f64::from(w / d)), [b.max.x, b.min.y, b.max.z]).expect("in the view");
    egui::pos2(x0 + uv[0] * w, y0 + uv[1] * d)
}

/// Job 1. The page of Contour1 is open, a pause of Setup2 is clicked, and then a point is
/// picked: with the pick armed before the click, after it, and by a call.
#[test]
fn job_1_a_pick_keeps_its_setup() {
    for armed in ["before", "after"] {
        let mut h = job();
        let was = [stored(&h, "Contour1"), stored(&h, "Contour1 Copy")];
        let s = st(&mut h);
        s.op_tab = crate::egui_app::op_tabs::SEC_LEADS;
        s.op_groups.show_only(s.op_ui.params.kind(), s.op_tab);
        h.run_steps(3);
        if armed == "before" {
            h.get_by_label("Pick start").scroll_to_me();
            h.run_steps(4);
            h.get_by_label("Pick start").click();
            h.run_steps(3);
            assert!(crate::start_exit_pick::collecting(&h.state().state), "the input state");
        }
        let pause = pause(&h);
        look(&mut h, &pause);
        assert_eq!(active(&h).as_deref(), Some("Setup2"), "{armed}");
        assert!(!crate::start_exit_pick::collecting(&h.state().state), "{armed}: the pick is over");
        assert!(h.query_by_label("Pick start").is_none(), "{armed}: its page is left, so it cannot start again");
        let at = corner(&h);
        click_viewport(&mut h, at);
        run_cmd(Cmd::Run, st(&mut h));
        h.run_steps(4);
        assert_eq!([stored(&h, "Contour1"), stored(&h, "Contour1 Copy")], was, "{armed}: no operation has the point: {}", *h.state().state.status);
        // The operation again: its stock is under the pointer again.
        look(&mut h, "Contour1");
        assert_eq!(active(&h).as_deref(), Some("Setup1"), "{armed}");
        assert!(crate::pick_home::other_setup(&h.state().state).is_none(), "{armed}: a pick is for this setup");
    }
}

fn ask(h: &mut H, tx: &std::sync::mpsc::Sender<Request>, name: &str, args: Value) -> Value {
    let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string();
    let (request, rx) = Request::pair(line);
    tx.send(request).expect("the inbox is open");
    h.run_steps(3);
    let reply: Value = serde_json::from_str(&rx.try_recv().expect("answered").expect("a line")).expect("json");
    assert_eq!(reply["result"]["isError"], json!(false), "{reply}");
    reply["result"]["structuredContent"].clone()
}

fn zero(h: &H, name: &str) -> Option<[f64; 3]> {
    let w = &h.state().state.world;
    let p = model::transform_of(w, &setup::wcs_entity(w, Some(name))?)?.pos;
    Some([p.x, p.y, p.z])
}

/// Job 2. An agent makes Setup1 active, the user looks at Setup2, and the agent sets the
/// work zero: it goes to Setup1, and the window stays at Setup2.
#[test]
fn job_2_an_agent_keeps_its_setup() {
    let mut h = job();
    look(&mut h, "Contour1 Copy");
    let (tx, inbox) = Inbox::channel();
    st(&mut h).mcp = Some(inbox);
    ask(&mut h, &tx, "activate_setup", json!({ "name": "Setup1" }));
    assert_eq!(active(&h).as_deref(), Some("Setup1"), "the window shows what the agent made active");
    look(&mut h, "Contour1 Copy");
    assert_eq!(active(&h).as_deref(), Some("Setup2"), "the input state");
    let theirs = zero(&h, "Setup2");
    ask(&mut h, &tx, "set_wcs", json!({ "origin": [4.0, 5.0, 6.0] }));
    assert_eq!((zero(&h, "Setup1"), zero(&h, "Setup2")), (Some([4.0, 5.0, 6.0]), theirs));
    assert_eq!(state_of(&h), (Some("Setup2".into()), UiTarget::Operation("Contour1 Copy".into())), "the user stays");
    assert!(h.state().state.status.contains("in Setup1"), "{}", *h.state().state.status);
    let told = ask(&mut h, &tx, "get_selection", json!({}));
    assert_eq!((&told["active_setup"], &told["shown_setup"]), (&json!("Setup1"), &json!("Setup2")));
    // A setup that the agent makes active is shown, and its next call is for that one.
    ask(&mut h, &tx, "activate_setup", json!({ "name": "Setup2" }));
    ask(&mut h, &tx, "set_wcs", json!({ "origin": [7.0, 8.0, 9.0] }));
    assert_eq!((zero(&h, "Setup1"), zero(&h, "Setup2")), (Some([4.0, 5.0, 6.0]), Some([7.0, 8.0, 9.0])));
    // An agent that made none active works on the one that the window shows.
    let mut h = job();
    let (tx, inbox) = Inbox::channel();
    st(&mut h).mcp = Some(inbox);
    look(&mut h, "Contour1 Copy");
    let told = ask(&mut h, &tx, "get_selection", json!({}));
    assert_eq!((&told["active_setup"], &told["shown_setup"]), (&json!("Setup2"), &json!("Setup2")));
}

/// Job 3. An operation of Setup1 is copied, and each paste goes to the setup of the marked
/// row, whose stock is under the page that opens.
#[test]
fn job_3_a_paste_has_one_destination() {
    for door in ["key", "key on the setup", "menu of the setup", "menu of the operation"] {
        for (copied, to) in [("Contour1", "Setup2"), ("Contour1 Copy", "Setup1")] {
            let mut h = job();
            look(&mut h, copied);
            run_cmd(Cmd::Copy, st(&mut h));
            h.run_steps(3);
            let there = if to == "Setup2" { "Contour1 Copy" } else { "Contour1" };
            let on_setup = door.ends_with("the setup");
            if on_setup { click(&mut h, &format!("Browser: {to}"), 0) } else { look(&mut h, there) }
            if door.starts_with("key") {
                run_cmd(Cmd::Paste, st(&mut h));
            } else {
                let s = st(&mut h);
                let (_, leaves) = panes::browser_rows(s);
                let ix = leaves.iter().position(|l| *l == if on_setup { Leaf::Setup(to.into()) } else { Leaf::Op(there.into()) }).expect("its row");
                let paste = |items: &[solidcraft_ui_kit::menu::Item]| {
                    fn find(items: &[solidcraft_ui_kit::menu::Item]) -> Option<String> {
                        items.iter().find_map(|i| if i.label == "Paste operation" { Some(i.id.clone()) } else { find(&i.children) })
                    }
                    find(items).expect("Paste operation")
                };
                let id = paste(&crate::egui_app::browser_menu::items(s, &leaves, ix));
                crate::egui_app::browser_menu::pick(&egui::Context::default(), s, &leaves, ix, &id);
            }
            h.run_steps(4);
            let s = &h.state().state;
            let UiTarget::Operation(made) = s.pane_target() else { panic!("{door}, {copied}: {:?}", s.pane_target()) };
            assert!(made != copied && made != there, "{door}, {copied}: {made} is new");
            assert_eq!(s.setup_of(&made).as_deref(), Some(to), "{door}, {copied}");
            assert_eq!(active(&h).as_deref(), Some(to), "{door}, {copied}: the page is over the stock of its setup");
        }
    }
}

/// Job 4. Undo and Redo of a setup that was made keep the operation that is open and its
/// setup together.
#[test]
fn job_4_undo_keeps_the_page_and_the_setup_together() {
    let mut h = job();
    click(&mut h, "Browser: Setup2", 0);
    st(&mut h).pending.push_back(CommandKind::AddSetup { carry: true });
    h.run_steps(4);
    assert_eq!(state_of(&h), (Some("Setup3".into()), page("Setup3")), "the input state");
    crate::egui_app::browser_pane::focus(st(&mut h), "Setup1");
    h.run_steps(3);
    look(&mut h, "Contour1");
    let want = (Some("Setup1".to_owned()), UiTarget::Operation("Contour1".into()));
    for (cmd, setups) in [(Cmd::Undo, 2), (Cmd::Redo, 3), (Cmd::Undo, 2)] {
        run_cmd(cmd, st(&mut h));
        h.run_steps(4);
        assert_eq!(setup::names(&h.state().state.world).len(), setups, "{cmd:?} ran");
        assert_eq!(state_of(&h), want, "{cmd:?}");
        assert_eq!(h.state().state.selected_names(), ["Contour1"], "{cmd:?}");
    }
    // The page of a setup too: Undo does not go to the setup that the new one came from.
    click(&mut h, "Browser: Setup1", 0);
    run_cmd(Cmd::Redo, st(&mut h));
    h.run_steps(4);
    assert_eq!(state_of(&h), (Some("Setup1".into()), page("Setup1")));
    // Undo of a delete opens the operation again, in its setup.
    look(&mut h, "Contour1 Copy");
    h.key_press(egui::Key::Delete);
    h.run_steps(4);
    assert!(!there(&h, "Contour1 Copy"), "{}", *h.state().state.status);
    crate::egui_app::browser_pane::focus(st(&mut h), "Setup1");
    h.run_steps(3);
    run_cmd(Cmd::Undo, st(&mut h));
    h.run_steps(4);
    assert!(there(&h, "Contour1 Copy"));
    let (now, page) = state_of(&h);
    let of = if let UiTarget::Operation(n) = &page { h.state().state.setup_of(n) } else { now.clone() };
    assert_eq!(of, now, "{page:?}");
}

/// Two shipped mills whose rapids differ.
fn two_mills() -> [(String, camcraft_app::machine::Machine); 2] {
    let rates = |m: &(String, camcraft_app::machine::Machine)| sim::Traverse::from_machine(&posting::machine_value_for(&(m.0.clone(), Some(m.1.clone()))));
    let all: Vec<_> = library::builtins().iter().filter(|e| e.kind == Some(camcraft_app::machine::Kind::Mill)).filter_map(|e| library::read_for_assign(&e.source).ok()).collect();
    let first = all.first().cloned().expect("a mill");
    let other = all.iter().find(|m| rates(m).xy != rates(&first).xy).cloned().expect("a mill with other rapids");
    [first, other]
}

/// Job 5. The simulation stands in a rapid of Setup1, and a click on an operation of
/// Setup2, on a machine with other rapids, moves neither its time nor its place.
#[test]
fn job_5_the_simulation_keeps_its_clock() {
    let mut h = job();
    let s = st(&mut h);
    for (name, machine) in ["Setup1", "Setup2"].into_iter().zip(two_mills()) {
        let own = SetSetupMachine::new(&s.world, name, Some((machine.0, Some(machine.1)))).expect("its machine");
        s.history.execute(&s.world, own);
    }
    s.doc_version += 1;
    for name in ["Contour1", "Contour1 Copy"] {
        s.run(CommandKind::GenerateOperation(name.into()));
    }
    h.run_steps(3);
    let s = st(&mut h);
    let sc = crate::egui_app::shell::cached_script(s);
    assert_eq!(sc.ops.len(), 2, "the input state: {}", *s.status);
    let (total, mut at) = (sc.total, 0.0);
    let steps = 2000_u32;
    for i in 1..steps {
        let t = sc.total * f64::from(i) / f64::from(steps);
        let f = sc.at(t);
        if f.op.is_some_and(|op| sc.ops[op] == "Contour1 Copy") {
            break;
        }
        if matches!(f.readout, sim::Readout::Rapid) {
            at = t;
        }
    }
    assert!(at > 0.0, "a rapid of Contour1");
    let place = sc.at(at).pos;
    s.sim = Some(Sim { t: at, playing: false, speed: 1.0 });
    look(&mut h, "Contour1 Copy");
    assert_eq!(active(&h).as_deref(), Some("Setup2"));
    let s = st(&mut h);
    let now = crate::egui_app::shell::cached_script(s);
    let t = s.sim.as_ref().expect("the simulation stays open").t;
    let p = now.at(t).pos;
    assert_eq!((t, now.total), (at, total), "the time");
    assert_eq!([p.x, p.y, p.z], [place.x, place.y, place.z], "the place");
}

/// A refusal of the post and a program that runs are of the project: a look does not make
/// them old.
#[test]
fn a_look_makes_no_answer_old() {
    let mut h = job();
    let s = st(&mut h);
    s.post_refusal = Some(crate::egui_app::post_refusal::PostRefusal::new(s, "p.nc".into(), "a reason".to_owned()));
    let stamp = s.post_stamp();
    look(&mut h, "Contour1 Copy");
    let s = &h.state().state;
    assert!(s.post_stamp() == stamp, "a post that runs goes on");
    let r = s.post_refusal.as_ref().expect("it stands");
    assert!(!r.toast_text(s.document_version()).contains("changed since"));
    st(&mut h).run(CommandKind::MarkOperationReviewed("Contour1".into()));
    st(&mut h).run(CommandKind::DeleteOperation("Contour1 Copy".into()));
    let s = &h.state().state;
    let r = s.post_refusal.as_ref().expect("it stands");
    assert!(r.toast_text(s.document_version()).contains("changed since"), "an edit does");
}
