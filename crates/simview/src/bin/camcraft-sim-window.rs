//! `camcraft-sim-window` (#2587): `camcraft-sim check` in a window. Build
//! and run it with
//! `cargo run -p camcraft-simview --features window --bin camcraft-sim-window -- [<check arguments>]`.
//! Provenance: our own tool over eframe's documented native runner and
//! rfd's documented file dialog.

use std::cell::Cell;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

use camcraft_simview::check::args::{self, Parsed};
use camcraft_simview::setup::Setup;
use camcraft_simview::window::{Pick, Shell};
use camcraft_simview::{EXIT_BAD_INPUT, EXIT_NOT_JUDGED, EXIT_OK};

struct App {
    shell: Shell,
    exit: Rc<Cell<u8>>,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.shell.draw(ui);
        self.exit.set(self.shell.exit_code());
    }
}

fn die(msg: &str) -> ExitCode {
    eprintln!("camcraft-sim-window: {msg}");
    ExitCode::from(EXIT_BAD_INPUT)
}

/// The system's file dialog.
fn pick(what: Pick) -> Option<PathBuf> {
    let (title, name, extensions) = what.words();
    rfd::FileDialog::new().set_title(title).add_filter(name, extensions).add_filter("All files", &["*"]).pick_file()
}

fn main() -> ExitCode {
    camcraft_simview::log_init();
    let raw: Vec<String> = std::env::args().skip(1).collect();
    // No argument, or a program alone, opens the setup page. Each other
    // command line is a whole one: it is refused here when it is not.
    let (setup, run) = match raw.as_slice() {
        [] => (Setup::default(), false),
        [program] if !program.starts_with('-') => (Setup { program: program.clone(), ..Setup::default() }, false),
        _ => match args::parse(&raw) {
            Ok(Parsed::Run(a)) => (Setup::of(&a), true),
            Ok(Parsed::Help) => {
                println!(
                    "camcraft-sim-window takes the arguments of `camcraft-sim check` and shows the result in a window.\n\
                     With no arguments, or with a G-code file alone, it opens on its setup page.\n\
                     It exits with the code of the check when the window closes (3 if the check had not ended, or if\n\
                     there was none for the setup shown).\n"
                );
                print!("{}", args::USAGE);
                return ExitCode::from(EXIT_OK);
            }
            Err(e) => return die(&e),
        },
    };
    let exit = Rc::new(Cell::new(EXIT_NOT_JUDGED));
    let shared = Rc::clone(&exit);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("camcraft-sim").with_inner_size([1100.0, 750.0]),
        ..Default::default()
    };
    let ran = eframe::run_native(
        "camcraft-sim-window",
        options,
        Box::new(move |_| {
            let mut shell = Shell::new(setup, Box::new(pick));
            if run {
                shell.check();
            }
            Ok(Box::new(App { shell, exit: shared }))
        }),
    );
    match ran {
        Ok(()) => ExitCode::from(exit.get()),
        Err(e) => die(&format!("the window did not open: {e}")),
    }
}
