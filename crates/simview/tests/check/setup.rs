//! #2587: the setup page with no UI: the arguments it makes, and what it
//! names when a field is missing or wrong.
//!
//! Gate map: covers camcraft-simview src/setup.rs and src/setup.
//!
//! Provenance: our own tests over our own command line.

use camcraft_simview::check::args::{parse, Args, Parsed};
use camcraft_simview::check::judge;
use camcraft_simview::setup::{Rotary, Setup, ToolRow};

use super::job::{job, Job};
use super::{program, tmp, STOCK, TOOLS};

fn parsed(words: &[&str]) -> Box<Args> {
    let raw: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
    match parse(&raw) {
        Ok(Parsed::Run(a)) => a,
        Ok(Parsed::Help) => panic!("help"),
        Err(e) => panic!("{e}"),
    }
}

/// A page that is filled as far as a check needs.
fn filled(program: &str) -> Setup {
    Setup {
        program: program.to_owned(),
        dialect: "fanuc".to_owned(),
        stock: ["-40", "-20", "-10", "40", "20", "0"].map(str::to_owned),
        tools: vec![ToolRow { diameter: "10".to_owned(), ..ToolRow::numbered(1) }],
        ..Setup::default()
    }
}

#[test]
fn a_page_made_from_arguments_makes_the_same_arguments() {
    let whole = [
        "a.nc", "--stock", "-40.125,-20,-10,40,20,0.1", "--machine", "m.mch", "--post", "p.cps", "--dialect", "haas",
        "--tools", "T1=6,T2=10.5:ball,T3=8:flute=20:holder=40x50:shank=8x30:no-center-cut,T4=6:probe,T5=3:center-cut,T6=4:ball:no-center-cut",
        "--wcs", "G54=-300,-200.5,-400", "--wcs", "G59=1,2,3", "--fixture", "0,0,0,1,1,1", "--fixture", "2,2,2,3,3,3.25",
        "--cell", "0.25", "--start", "0,0,100", "--passive-m", "10,M11", "--comp", "wear",
    ];
    let job = ["a.nc", "--job", "part.camproj", "--setup", "Setup 1", "--dialect", "fanuc", "--comp", "radius", "--start", "1,2,3"];
    let axis = |flag: &'static str, sense: &'static str| vec!["a.nc", "--stock", STOCK, "--tools", TOOLS, "--dialect", "fanuc", flag, sense];
    let cases = [whole.to_vec(), job.to_vec(), axis("--indexed-a", "+X"), axis("--indexed-a", "-X"), axis("--continuous-a", "+X"), axis("--continuous-a", "-X")];
    for words in cases {
        let a = parsed(&words);
        assert_eq!(Setup::of(&a).args().expect("the page is whole"), a, "{words:?}");
    }
}

#[test]
fn an_empty_page_names_each_thing_that_is_missing() {
    let why = Setup::default().args().expect_err("nothing is stated");
    assert_eq!(
        why,
        [
            "Program: no G-code file is chosen",
            "Machine: choose the control (the dialect of the program), or a post file that names it",
            "Stock: no size is stated",
            "Tools: no tool is stated",
        ]
    );
    let why = Setup { from_project: true, dialect: "fanuc".to_owned(), program: "a.nc".to_owned(), ..Setup::default() }.args();
    assert_eq!(why.expect_err("no project"), ["Project: no CamCraft project is chosen"]);
}

#[test]
fn a_field_that_is_not_a_number_is_named_and_not_read() {
    let mut s = filled("a.nc");
    s.stock[4] = "20,5".to_owned();
    s.stock[5] = String::new();
    s.tools[0].holder[1] = "50".to_owned();
    s.tools.push(ToolRow { number: "x".to_owned(), ..ToolRow::default() });
    s.tools.push(ToolRow { flute: "inf".to_owned(), diameter: "3".to_owned(), ..ToolRow::numbered(7) });
    s.wcs[1][0] = "5".to_owned();
    s.start[2] = "z".to_owned();
    s.fixtures.push(Default::default());
    let why = s.args().expect_err("bad fields").join("\n");
    for want in [
        "Stock: Y to is not a number: \"20,5\"",
        "Stock: Z to is empty",
        "Tool T1, holder: diameter is empty",
        "Tools, row 2: the T number is not a whole number: \"x\"",
        "Tool T7: flute length is not a number: \"inf\"",
        "Fixture 1: X from is empty",
        "Work offset G55: Y is empty",
        "Start position: X is empty",
        "Start position: Z is not a number: \"z\"",
    ] {
        assert!(why.contains(want), "{want}\n--\n{why}");
    }
}

#[test]
fn the_parser_of_the_command_line_judges_the_values() {
    let mut s = filled("a.nc");
    s.stock[3] = "-50".to_owned();
    assert!(s.args().expect_err("a stock turned inside out")[0].contains("--stock needs x0 < x1"));
    let mut s = filled("a.nc");
    s.tools.push(s.tools[0].clone());
    assert!(s.args().expect_err("a tool two times")[0].contains("--tools states T1 two times"));
}

#[test]
fn a_file_name_that_looks_like_an_option_is_a_file() {
    assert_eq!(filled("--help").args().expect("a file").program, "./--help");
}

#[test]
fn the_side_that_is_not_chosen_is_kept_and_not_used() {
    let mut s = filled("a.nc");
    s.rotary = Rotary::Indexed;
    s.project = "part.camproj".to_owned();
    s.project_setup = "S".to_owned();
    let a = s.args().expect("typed");
    assert_eq!((a.job, a.setup, a.tools.len()), (None, None, 1));
    s.from_project = true;
    let a = s.args().expect("from the project");
    assert_eq!((a.job.as_deref(), a.setup.as_deref()), (Some("part.camproj"), Some("S")));
    assert!(a.tools.is_empty() && a.indexed_a.is_none(), "{a:?}");
}

#[test]
fn the_tools_of_the_program_are_added_with_no_size() {
    let text = "(T9 IS IN A COMMENT)\nT1 M6\nG0 X1 ; T8\nN20 T0012M06\nT1\nt3 m6\n";
    let mut s = filled(&tmp("setup-tools.nc", text));
    assert_eq!(s.add_program_tools(), Ok(vec![3, 12]));
    let numbers: Vec<&str> = s.tools.iter().map(|t| t.number.as_str()).collect();
    assert_eq!(numbers, ["1", "3", "12"]);
    // No size is guessed: the page names it.
    assert_eq!(s.args().expect_err("no size"), ["Tool T3: diameter is empty", "Tool T12: diameter is empty"]);
    assert_eq!(s.add_program_tools(), Ok(vec![]));
    s.program = "/no/such/file.nc".to_owned();
    assert!(s.add_program_tools().expect_err("no file").contains("cannot read /no/such/file.nc"));
}

#[test]
fn the_check_of_a_page_is_the_check_of_the_command_line() {
    let file = tmp("setup-check.nc", &program(""));
    let by_hand = judge(&filled(&file).args().expect("whole")).expect("judged");
    let by_words = judge(&parsed(&[&file, "--stock", STOCK, "--tools", "T1=10", "--dialect", "fanuc"])).expect("judged");
    assert_eq!(by_hand.text(), by_words.text());
}

#[test]
fn a_project_is_read_to_show_what_it_gives() {
    let dir = job().write();
    let read = |project: &str| {
        let mut read = Setup { project: project.to_owned(), from_project: true, ..Setup::default() }.read_project();
        loop {
            if let Some(r) = read.poll() {
                return r.map(<[String]>::to_vec).map_err(str::to_owned);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    let lines = read(&dir).expect("a job").join("\n");
    for want in ["job stock: box X-40.000..40.000", "G54", "T1: diameter 10 mm"] {
        assert!(lines.contains(want), "{want}\n--\n{lines}");
    }
    // What the job cannot state is shown, not left out.
    let mesh = Job { stock: r#""stock_source":"mesh","stock":{"file":"part.stl"}"#.to_owned(), solids: vec![], ..job() };
    let lines = read(&mesh.write()).expect("a job").join("\n");
    for want in ["a mesh stock is not judged", "fixtures: 0", "fixtures not whole: the job lists no workholding"] {
        assert!(lines.contains(want), "{want}\n--\n{lines}");
    }
    assert!(read("part.stl").expect_err("no project").contains("not a sim job directory"));
}
