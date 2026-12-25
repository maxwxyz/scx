// Written for solidcorex. Apache-2.0.
//! The process that runs the inputs of one target, and the watch over it.

use std::fs;
use std::io::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use scx_fuzz::mutate::{Rng, mutate};
use scx_fuzz::seeds;
use scx_fuzz::target::{Answer, Target};
use scx_num::budget::Stop;

/// The exit code of a worker whose input took too long or too much memory: the input is kept.
pub const ENDED: i32 = 3;
/// The most memory a worker may hold, in bytes: five times what the seeds and their changes take.
const MEMORY: u64 = 512 << 20;
/// The most findings a run keeps of a kind that names no place (`timeout`, `memory`, `abort`), and
/// the most inputs kept that were only slow.
const EACH: usize = 10;
/// The most inputs kept to change further.
const POOL: usize = 5000;

/// The time since a start. A fuzz run is measured in time and no result of scx's comes from it.
#[allow(clippy::disallowed_types)]
pub struct Clock(std::time::Instant);

#[allow(clippy::disallowed_types)]
impl Clock {
    pub fn start() -> Self {
        Self(std::time::Instant::now())
    }

    pub fn passed(&self) -> Duration {
        self.0.elapsed()
    }
}

/// The directory of one target's findings. What earlier runs left in it stays.
pub struct Findings(PathBuf);

impl Findings {
    pub fn at(dir: &Path) -> Result<Self, String> {
        for part in ["findings", "stopped"] {
            fs::create_dir_all(dir.join(part)).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        Ok(Self(dir.to_path_buf()))
    }

    /// The directory at the start of a run, which has found nothing yet.
    pub fn of_new_run(dir: &Path) -> Result<Self, String> {
        let findings = Self::at(dir)?;
        let _ = fs::remove_file(findings.current());
        let list = findings.list();
        fs::write(&list, "").map_err(|e| format!("{}: {e}", list.display()))?;
        Ok(findings)
    }

    /// Keeps up to [`EACH`] inputs that came back only once their stop flag was set: no finding,
    /// but slow for their size.
    fn keep_stopped(&self, text: &str) -> Result<(), String> {
        let mut files = (1..=EACH).map(|n| self.0.join("stopped").join(format!("{n}.step")));
        let Some(file) = files.find(|f| !f.exists()) else {
            return Ok(());
        };
        fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))
    }

    /// The input about to run, for the process that finds this one ended.
    fn current(&self) -> PathBuf {
        self.0.join("current.step")
    }

    /// The names of the findings of the run going on, a line each: its processes come and go.
    fn list(&self) -> PathBuf {
        self.0.join("found.txt")
    }

    /// The names of what this run found.
    pub fn of_run(&self) -> Result<Vec<String>, String> {
        let list = self.list();
        let text = fs::read_to_string(&list).map_err(|e| format!("{}: {e}", list.display()))?;
        Ok(text.lines().map(str::to_owned).collect())
    }

    /// Keeps `text` as a finding of this run, up to `most` of one `kind`, as `KIND-N`: the first
    /// `N` no other input has, one of an earlier run included.
    fn keep(
        &self,
        target: Target,
        (kind, most): (&str, usize),
        detail: &str,
        text: &str,
    ) -> Result<(), String> {
        let of_run = self.of_run()?;
        let is_kind = |l: &&String| l.rsplit_once('-').is_some_and(|(k, _)| k == kind);
        if of_run.iter().filter(is_kind).count() >= most {
            return Ok(());
        }
        let dir = self.0.join("findings");
        let mut n = 1;
        let (name, file) = loop {
            let name = format!("{kind}-{n}");
            let file = dir.join(format!("{name}.step"));
            if !file.exists() || fs::read(&file).is_ok_and(|t| t == text.as_bytes()) {
                break (name, file);
            }
            n += 1;
        };
        if of_run.contains(&name) {
            return Ok(());
        }
        // One line, whatever the input put into the message.
        let detail: String = detail.escape_debug().take(2000).collect();
        println!("{}: FOUND {name}: {detail}", target.name());
        fs::write(&file, text)
            .and_then(|()| fs::write(file.with_extension("txt"), detail))
            .and_then(|()| fs::OpenOptions::new().append(true).open(self.list()))
            .and_then(|mut list| writeln!(list, "{name}"))
            .map_err(|e| format!("{}: {e}", file.display()))
    }

    /// Keeps the input that ended its process.
    pub fn keep_abort(&self, target: Target, detail: &str) -> Result<(), String> {
        let file = self.current();
        let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        self.keep(target, ("abort", EACH), detail, &text)
    }
}

/// The last panic: where it was raised, and its message.
static PANIC: Mutex<Option<(String, String)>> = Mutex::new(None);

/// Keeps each panic's place in [`PANIC`] in place of printing it.
fn hear_panics() {
    std::panic::set_hook(Box::new(|info| {
        let place = info.location().map_or_else(String::new, |l| {
            let file = l.file();
            let from = file.rfind("crates/").unwrap_or(0);
            format!("{}:{}", file.get(from..).unwrap_or(file), l.line())
        });
        let text = info.payload_as_str().unwrap_or("").to_owned();
        PANIC
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert((place, text));
    }));
}

/// `text` as a file name: letters, digits and dashes.
fn slug(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// Runs one input: what the answer held, or the finding's name and detail.
fn one(target: Target, text: &str, stop: &Stop) -> Result<Answer, (String, String)> {
    match catch_unwind(AssertUnwindSafe(|| target.run(text, stop))) {
        Ok(Ok(answer)) => Ok(answer),
        Ok(Err(b)) => Err((b.rule, b.detail)),
        Err(_) => {
            let (place, text) = PANIC
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take()
                .unwrap_or_default();
            Err((
                format!("panic-{}", slug(&place)),
                format!("{place}: {text}"),
            ))
        }
    }
}

/// An input being run and the watch over it: made as it starts, and its own.
struct Input {
    text: String,
    since: Clock,
    stop: Stop,
}

/// What the thread that runs the inputs shares with the one that watches it.
#[derive(Default)]
struct Shared {
    /// The input being run; none between two.
    running: Mutex<Option<Arc<Input>>>,
    /// The one running is given up: no other follows.
    given_up: AtomicBool,
    /// The time is over: no other input starts.
    over: AtomicBool,
    /// Every input is run.
    done: AtomicBool,
    /// The inputs started.
    started: AtomicU64,
    /// The inputs stopped by their flag.
    stopped: AtomicU64,
    /// The inputs kept to change further.
    kept: AtomicU64,
}

impl Shared {
    fn running(&self) -> MutexGuard<'_, Option<Arc<Input>>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn start(&self, text: String) -> Arc<Input> {
        let input = Arc::new(Input {
            text,
            since: Clock::start(),
            stop: Stop::new(),
        });
        *self.running() = Some(Arc::clone(&input));
        self.started.fetch_add(1, Ordering::SeqCst);
        input
    }

    /// The input came back. Does not return where the watch gave it up: the process ends.
    fn end(&self) {
        *self.running() = None;
        while self.given_up.load(Ordering::SeqCst) {
            std::thread::park();
        }
    }

    /// Sets the stop flag of the input running, or gives it up, where its time or the memory is
    /// over. It is the one running until this returns: [`Shared::end`] waits for the lock.
    fn look(&self, target: Target) -> Option<End> {
        let running = self.running();
        let input = running.as_ref()?;
        let passed = input.since.passed();
        if target.stop_after().is_some_and(|t| passed > t) && !input.stop.is_set() {
            input.stop.set();
            self.stopped.fetch_add(1, Ordering::SeqCst);
        }
        let (kind, detail) = if passed > target.give_up_after() {
            let after = target.stop_after().map_or_else(String::new, |t| {
                let after = passed.saturating_sub(t).as_secs();
                format!(", {after} s after its stop flag was set")
            });
            let detail = format!("still running after {} s{after}", passed.as_secs());
            ("timeout", detail)
        } else {
            let held = memory().filter(|m| *m > MEMORY)?;
            ("memory", format!("{held} bytes held"))
        };
        self.given_up.store(true, Ordering::SeqCst);
        Some(End::GivenUp {
            input: Arc::clone(input),
            kind,
            detail,
        })
    }
}

/// How a watch ended.
enum End {
    /// Every input came back.
    Done,
    /// This one is a finding of this kind.
    GivenUp {
        input: Arc<Input>,
        kind: &'static str,
        detail: String,
    },
}

/// Watches over the inputs until all are run or one takes too much. After `total` no other
/// starts, and the one running then has its own time to the end.
fn watch(target: Target, shared: &Shared, total: Duration) -> End {
    let clock = Clock::start();
    let mut said = 0;
    loop {
        std::thread::sleep(Duration::from_millis(20));
        if shared.done.load(Ordering::SeqCst) {
            return End::Done;
        }
        if let Some(end) = shared.look(target) {
            return end;
        }
        let ends = clock.passed() > total && !shared.over.swap(true, Ordering::SeqCst);
        let minute = clock.passed().as_secs() / 60;
        if minute != said || ends {
            said = minute;
            println!(
                "{}: {} s, {} inputs, {} kept to change further, {} stopped by their flag",
                target.name(),
                clock.passed().as_secs(),
                shared.started.load(Ordering::SeqCst),
                shared.kept.load(Ordering::SeqCst),
                shared.stopped.load(Ordering::SeqCst),
            );
        }
    }
}

/// The memory this process holds, in bytes, where the system says (Linux).
fn memory() -> Option<u64> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:"))?;
    let kib: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(kib * 1024)
}

/// Runs the seeds and then changed ones for `total`, keeping what it finds in `dir`.
pub fn work(target: Target, total: Duration, seed: u64, dir: &Path) -> Result<ExitCode, String> {
    let findings = Arc::new(Findings::at(dir)?);
    let mut pool = match target {
        Target::Trap => ["", "RULE", "PANIC", "STACK"].map(str::to_owned).to_vec(),
        _ => seeds::all()?,
    };
    let shared = Arc::new(Shared::default());
    hear_panics();
    let mut inputs = {
        let (findings, shared) = (Arc::clone(&findings), Arc::clone(&shared));
        move || -> Result<(), String> {
            let mut rng = Rng::new(seed);
            let mut known = std::collections::BTreeSet::new();
            // In an order of this process's own: a seed that ends the process does not keep the
            // same ones after it from being run each time.
            let mut first = pool.clone();
            for i in (1..first.len()).rev() {
                first.swap(i, rng.below(i + 1));
            }
            while !shared.over.load(Ordering::SeqCst) {
                let from_seed = first.pop();
                let fresh = from_seed.is_none();
                let text = from_seed.unwrap_or_else(|| {
                    let of = |rng: &mut Rng| rng.pick(&pool).map_or("", String::as_str);
                    let (base, other) = (of(&mut rng), of(&mut rng));
                    mutate(&mut rng, base, other, target.changes())
                });
                fs::write(findings.current(), &text).map_err(|e| e.to_string())?;
                let input = shared.start(text);
                let got = one(target, &input.text, &input.stop);
                shared.end();
                match got {
                    Err((name, detail)) => {
                        findings.keep(target, (&name, 1), &detail, &input.text)?;
                    }
                    // Not kept to change further: it would slow every input made from it.
                    Ok(_) if input.stop.is_set() => findings.keep_stopped(&input.text)?,
                    Ok(answer) => {
                        let before = known.len();
                        known.extend(answer.0);
                        if fresh && known.len() > before && pool.len() < POOL {
                            pool.push(input.text.clone());
                            shared.kept.fetch_add(1, Ordering::SeqCst);
                        }
                    }
                }
            }
            Ok(())
        }
    };
    let worker = std::thread::spawn({
        let shared = Arc::clone(&shared);
        move || {
            let ended = inputs();
            shared.done.store(true, Ordering::SeqCst);
            ended
        }
    });
    match watch(target, &shared, total) {
        End::GivenUp {
            input,
            kind,
            detail,
        } => {
            findings.keep(target, (kind, EACH), &detail, &input.text)?;
            // Not a return: the input may still be running.
            std::process::exit(ENDED);
        }
        End::Done => match worker.join() {
            Ok(ended) => ended.map(|()| ExitCode::SUCCESS),
            Err(_) => Err("the harness panicked".to_owned()),
        },
    }
}

/// Runs the input in `file` once and says what came of it.
pub fn replay(target: Target, file: &Path) -> Result<ExitCode, String> {
    let bytes = fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let shared = Arc::new(Shared::default());
    hear_panics();
    let clock = Clock::start();
    let input = shared.start(text);
    let worker = std::thread::spawn({
        let shared = Arc::clone(&shared);
        move || {
            let got = one(target, &input.text, &input.stop);
            shared.end();
            shared.done.store(true, Ordering::SeqCst);
            got
        }
    });
    let found = match watch(target, &shared, Duration::MAX) {
        End::GivenUp { kind, detail, .. } => Some((kind.to_owned(), detail)),
        End::Done => match worker.join() {
            Ok(got) => got.err(),
            Err(_) => Some(("panic".to_owned(), String::new())),
        },
    };
    let ms = clock.passed().as_millis();
    let Some((name, detail)) = found else {
        println!("no finding ({ms} ms)");
        return Ok(ExitCode::SUCCESS);
    };
    println!("FOUND {name}: {} ({ms} ms)", detail.escape_debug());
    // Not a return: the input may still be running.
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A worker that runs `inputs`, each for its time, until the watch says no other starts.
    fn worker(shared: &Arc<Shared>, inputs: &'static [(&str, u64)]) {
        let shared = Arc::clone(shared);
        std::thread::spawn(move || {
            for (text, ms) in inputs {
                if shared.over.load(Ordering::SeqCst) {
                    break;
                }
                let _input = shared.start((*text).to_owned());
                std::thread::sleep(Duration::from_millis(*ms));
                shared.end();
            }
            shared.done.store(true, Ordering::SeqCst);
        });
    }

    /// The input running when the time is over is watched to its own end; no other starts.
    #[test]
    fn the_last_input_has_its_own_time() {
        let shared = Arc::new(Shared::default());
        worker(&shared, &[("short", 300), ("next", 300)]);
        assert!(matches!(
            watch(Target::Trap, &shared, Duration::ZERO),
            End::Done
        ));
        assert_eq!(shared.started.load(Ordering::SeqCst), 1);

        // One that does not come back in time is a finding, and holds the input itself.
        let shared = Arc::new(Shared::default());
        worker(&shared, &[("long", 1500), ("next", 300)]);
        let End::GivenUp { input, kind, .. } = watch(Target::Trap, &shared, Duration::ZERO) else {
            panic!("no finding");
        };
        assert_eq!((input.text.as_str(), kind), ("long", "timeout"));
        // It came back meanwhile: the worker goes no further.
        std::thread::sleep(Duration::from_millis(1000));
        assert_eq!(shared.started.load(Ordering::SeqCst), 1);
        assert!(!shared.done.load(Ordering::SeqCst));
    }

    /// The time of one input is not counted against the next: each has a second here.
    #[test]
    fn each_input_has_its_own_time() {
        let shared = Arc::new(Shared::default());
        worker(&shared, &[("a", 600), ("b", 600), ("c", 600)]);
        assert!(matches!(
            watch(Target::Trap, &shared, Duration::MAX),
            End::Done
        ));
        assert_eq!(shared.started.load(Ordering::SeqCst), 3);
    }
}
