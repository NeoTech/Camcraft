//! #10170: random jobs with fixtures of another setup, against a judge of our own. No program
//! posts with no question while the tool goes through such a fixture, and the question holds no
//! clear program but for two reasons, which it counts. The judge reads the posted program, with the
//! moves between the cuts and the rapids from a place that it does not state (`posted_moves`), through
//! each mill post that we ship. The default count is small; `cargo --config "env.CAMCRAFT_RANDOM_JOBS='1600'"`
//! reads more, and it prints the counts.
//! Provenance: our own jobs, over the job of `turn_fixture_casting`.
use super::between_cuts::post;
use super::posted_moves::{can_strike, strikes};
use super::posted_words::in_iso;
use super::random_job::{Random, generated, job, names, raw_stock_only};
use super::*;
use camcraft_app::commands::{ConfirmFixturesOff, MarkOperationReviewed};
use camcraft_app::commands::turn_places::review_notes;
use camcraft_app::fixture_elsewhere::questions;

const QUESTION: &str = "Are they all off the machine";
/// The jobs by the judge (through a fixture, clear) and the first answer of the post: it posts, a
/// question, a note only, another refusal.
type Table = [[usize; 4]; 2];

/// The person marks each note as read.
fn read_the_notes(world: &World, h: &mut History) {
    for name in names(world) {
        if !review_notes(world, &model::find_by_name(world, &name).expect("the operation")).is_empty() {
            h.execute(world, MarkOperationReviewed::new(world, &name).expect("review"));
        }
    }
}

/// The person says yes to each question that waits. Was there one?
fn yes_to_all(world: &World, h: &mut History) -> bool {
    let waits: Vec<String> = questions(world).into_iter().filter(|q| !q.answered).filter_map(|q| q.setup).collect();
    waits.iter().for_each(|setup| h.execute(world, ConfirmFixturesOff::yes(world, setup).expect("a question that waits")));
    !waits.is_empty()
}

/// The counts, and the jobs that are not right.
#[derive(Default)]
struct Counts {
    end: Table,
    /// The same for the jobs with a fixture between two cuts or copies.
    between: Table,
    /// Too near to say; no job or no path; no program after each answer.
    left_out: [usize; 3],
    /// The program goes through a fixture, and it posts with no word, or after the notes only.
    wrong: Vec<String>,
    /// The program is clear, and the question holds it: no rapid after a tool change can meet the
    /// fixture, so it stands in the way that another post takes, or beside the stock.
    needless: Vec<String>,
    /// The same, and a rapid after a tool change can: nobody says where the change leaves X and Y.
    after_a_change: Vec<String>,
    /// The same, in a job where the program pauses before a further setup: a stop has no proof, so each
    /// fixture near the work of that setup asks.
    after_a_pause: Vec<String>,
    /// The last refusal of each job that has no program.
    refused: Vec<String>,
    /// The jobs by the post: through a fixture, clear.
    by_post: std::collections::BTreeMap<&'static str, [usize; 2]>,
}

fn add(to: &mut Table, more: Table) {
    (0..2).for_each(|a| (0..4).for_each(|b| to[a][b] += more[a][b]));
}

fn read(seed: u64, all: &mut Counts) {
    let mut r = Random(seed);
    let made = job(&mut r).and_then(|(world, mut h, said, name, between)| {
        raw_stock_only(&world, &mut h);
        generated(&world, &mut h).then_some((world, h, said, name, between))
    });
    let Some((world, mut h, said, name, between)) = made else {
        all.left_out[1] += 1;
        return;
    };
    let noted = names(&world).iter().any(|n| !review_notes(&world, &model::find_by_name(&world, n).expect("the operation")).is_empty());
    let first = post(&world);
    read_the_notes(&world, &mut h);
    let after_notes = post(&world);
    let waits = yes_to_all(&world, &mut h);
    let program = match post(&world) {
        Ok(program) => in_iso(name, &program),
        Err(why) => {
            all.left_out[2] += 1;
            all.refused.push(format!("{name}: {said}: {}", why.chars().take(160).collect::<String>()));
            return;
        }
    };
    let hit = match (can_strike(&world, &program, false), strikes(&world, &program)) {
        (true, _) | (_, Some(true)) => true,
        (_, Some(false)) => false,
        (_, None) => {
            all.left_out[0] += 1;
            return;
        }
    };
    all.by_post.entry(name).or_default()[usize::from(!hit)] += 1;
    let how = match &first {
        Ok(_) => 0,
        Err(why) if why.contains(QUESTION) => 1,
        Err(_) if noted => 2,
        Err(_) => 3,
    };
    let mut one = Table::default();
    one[usize::from(!hit)][how] = 1;
    add(&mut all.end, one);
    if between {
        add(&mut all.between, one);
    }
    if hit && (first.is_ok() || after_notes.is_ok()) {
        all.wrong.push(format!("job {seed}: {said}"));
    }
    if !hit && waits {
        let to = if said.contains("a slot of Setup3") {
            &mut all.after_a_pause
        } else if can_strike(&world, &program, true) { &mut all.after_a_change } else { &mut all.needless };
        to.push(format!("job {seed}: {said}"));
    }
}

#[test]
fn no_random_job_posts_through_a_fixture_of_another_setup_with_no_word() {
    let jobs: u64 = std::env::var("CAMCRAFT_RANDOM_JOBS").ok().and_then(|n| n.parse().ok()).unwrap_or(40);
    const LANES: u64 = 4;
    let lane = |k: u64| {
        let mut all = Counts::default();
        (0..jobs).filter(|i| i % LANES == k).for_each(|i| read(10_170_000 + i * 7919, &mut all));
        all
    };
    let mut all = Counts::default();
    std::thread::scope(|s| {
        let lanes: Vec<_> = (0..LANES).map(|k| s.spawn(move || lane(k))).collect();
        for one in lanes {
            let one = one.join().expect("a lane");
            add(&mut all.end, one.end);
            add(&mut all.between, one.between);
            (0..3).for_each(|i| all.left_out[i] += one.left_out[i]);
            all.wrong.extend(one.wrong);
            all.needless.extend(one.needless);
            all.after_a_change.extend(one.after_a_change);
            all.after_a_pause.extend(one.after_a_pause);
            all.refused.extend(one.refused);
            for (name, n) in one.by_post {
                let to = all.by_post.entry(name).or_default();
                (0..2).for_each(|i| to[i] += n[i]);
            }
        }
    });
    println!("{jobs} jobs; [posts, question, note only, another refusal]: through a fixture {:?}, clear {:?}", all.end[0], all.end[1]);
    println!("of these with a fixture between two cuts: through a fixture {:?}, clear {:?}", all.between[0], all.between[1]);
    println!("too near to say, not made, no program after each answer: {:?}", all.left_out);
    println!("through a fixture with no question: {}\n{}", all.wrong.len(), all.wrong.join("\n"));
    println!("clear, and held for a rapid after a tool change: {}\n{}", all.after_a_change.len(), all.after_a_change.join("\n"));
    println!("clear, and held with a pause before a further setup: {}\n{}", all.after_a_pause.len(), all.after_a_pause.join("\n"));
    println!("clear, and held for the way of another post: {}\n{}", all.needless.len(), all.needless.join("\n"));
    println!("no program: {}", all.refused.join("\n"));
    println!("by post [through a fixture, clear]: {:#?}", all.by_post);
    assert!(all.end[0][1] > 0 && all.end[1][0] > 0, "the jobs say something");
    assert!(all.wrong.is_empty(), "{} go through a fixture with no question", all.wrong.len());
    // The needless questions of milling with no stop are few: each fifth clear program at most.
    let (needless, clear) = (all.needless.len() + all.after_a_change.len(), all.end[1].iter().sum::<usize>());
    assert!(needless * 5 <= clear, "{needless} of {clear} clear programs are held");
}
