// Written for solidcorex. Apache-2.0.
//! The process that runs the inputs of one target, and the watch over it.

use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use scx_fuzz::mutate::{Rng, mutate};
use scx_fuzz::seeds;
use scx_fuzz::target::{Answer, Target};
use scx_num::budget::Stop;

/// The exit code of a worker whose input took too long or too much memory: the input is kept.
pub const ENDED: i32 = 3;
/// The most memory a worker may hold, in bytes: five times what the seeds and their changes take.
const MEMORY: u64 = 512 << 20;
/// The most findings kept of one name without a place in the code (`timeout`, `memory`, `abort`).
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

/// The directory of one target's findings.
pub struct Findings(PathBuf);

impl Findings {
    pub fn at(dir: &Path) -> Result<Self, String> {
        for part in ["findings", "stopped"] {
            fs::create_dir_all(dir.join(part)).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        Ok(Self(dir.to_path_buf()))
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

    fn current(&self) -> PathBuf {
        self.0.join("current.step")
    }

    /// The findings' input files.
    fn files(&self) -> Result<Vec<PathBuf>, String> {
        let dir = self.0.join("findings");
        let mut v: Vec<PathBuf> = fs::read_dir(&dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .filter_map(|e| Some(e.ok()?.path()))
            .filter(|p| p.extension().is_some_and(|e| e == "step"))
            .collect();
        v.sort();
        Ok(v)
    }

    pub fn count(&self) -> Result<usize, String> {
        Ok(self.files()?.len())
    }

    /// Keeps `text` as the finding `name`: the first of that name.
    fn keep(&self, target: Target, name: &str, detail: &str, text: &str) -> Result<(), String> {
        let file = self.0.join("findings").join(format!("{name}.step"));
        if file.exists() {
            return Ok(());
        }
        // One line, whatever the input put into the message.
        let detail: String = detail.escape_debug().take(2000).collect();
        println!("{}: FOUND {name}: {detail}", target.name());
        fs::write(&file, text)
            .and_then(|()| fs::write(file.with_extension("txt"), detail))
            .map_err(|e| format!("{}: {e}", file.display()))
    }

    /// Keeps the input running now, up to [`EACH`] of one `kind`.
    pub fn keep_current(&self, target: Target, kind: &str, detail: &str) -> Result<(), String> {
        let text = fs::read_to_string(self.current()).map_err(|e| e.to_string())?;
        for n in 1..=EACH {
            let name = format!("{kind}-{n}");
            if !self
                .0
                .join("findings")
                .join(format!("{name}.step"))
                .exists()
            {
                return self.keep(target, &name, detail, &text);
            }
        }
        Ok(())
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

/// What the thread that runs the inputs shares with the one that watches it.
#[derive(Default)]
struct Shared {
    /// The inputs started.
    started: AtomicU64,
    /// The stop flag of the one running.
    stop: Mutex<Arc<Stop>>,
    /// The inputs stopped by their flag.
    stopped: AtomicU64,
    /// The inputs kept to change further.
    kept: AtomicU64,
    /// Every input is run.
    done: AtomicBool,
}

impl Shared {
    fn next(&self) -> Arc<Stop> {
        let stop = Arc::new(Stop::new());
        *self.stop.lock().unwrap_or_else(PoisonError::into_inner) = Arc::clone(&stop);
        self.started.fetch_add(1, Ordering::SeqCst);
        stop
    }
}

/// How a watch ended.
enum End {
    Done,
    Time,
    /// The input running then is a finding of this kind.
    Kept(&'static str, String),
}

/// Watches over the inputs until all are run, `total` is over, or one takes too much.
fn watch(target: Target, shared: &Shared, total: Duration) -> End {
    let clock = Clock::start();
    let (mut at, mut since, mut said) = (0, Clock::start(), 0);
    loop {
        std::thread::sleep(Duration::from_millis(20));
        if shared.done.load(Ordering::SeqCst) {
            return End::Done;
        }
        let now = shared.started.load(Ordering::SeqCst);
        if now != at {
            (at, since) = (now, Clock::start());
        }
        let stop = Arc::clone(&shared.stop.lock().unwrap_or_else(PoisonError::into_inner));
        if target.stop_after().is_some_and(|t| since.passed() > t) && !stop.is_set() {
            stop.set();
            shared.stopped.fetch_add(1, Ordering::SeqCst);
        }
        if since.passed() > target.give_up_after() {
            let after = target.stop_after().map_or_else(String::new, |t| {
                format!(
                    ", {} s after its stop flag was set",
                    since.passed().saturating_sub(t).as_secs()
                )
            });
            return End::Kept(
                "timeout",
                format!("still running after {} s{after}", since.passed().as_secs()),
            );
        }
        if let Some(held) = memory().filter(|m| *m > MEMORY) {
            return End::Kept("memory", format!("{held} bytes held"));
        }
        let minute = clock.passed().as_secs() / 60;
        if minute != said || clock.passed() > total {
            said = minute;
            println!(
                "{}: {} s, {now} inputs, {} kept to change further, {} stopped by their flag",
                target.name(),
                clock.passed().as_secs(),
                shared.kept.load(Ordering::SeqCst),
                shared.stopped.load(Ordering::SeqCst),
            );
        }
        if clock.passed() > total {
            return End::Time;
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
            loop {
                let from_seed = first.pop();
                let fresh = from_seed.is_none();
                let text = from_seed.unwrap_or_else(|| {
                    let of = |rng: &mut Rng| rng.pick(&pool).map_or("", String::as_str);
                    let (base, other) = (of(&mut rng), of(&mut rng));
                    mutate(&mut rng, base, other, target.changes())
                });
                fs::write(findings.current(), &text).map_err(|e| e.to_string())?;
                let stop = shared.next();
                match one(target, &text, &stop) {
                    Err((name, detail)) => findings.keep(target, &name, &detail, &text)?,
                    // Not kept to change further: it would slow every input made from it.
                    Ok(_) if stop.is_set() => findings.keep_stopped(&text)?,
                    Ok(answer) => {
                        let before = known.len();
                        known.extend(answer.0);
                        if fresh && known.len() > before && pool.len() < POOL {
                            pool.push(text);
                            shared.kept.fetch_add(1, Ordering::SeqCst);
                        }
                    }
                }
            }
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
        End::Time => Ok(ExitCode::SUCCESS),
        End::Kept(kind, detail) => {
            findings.keep_current(target, kind, &detail)?;
            std::process::exit(ENDED);
        }
        End::Done => match worker.join() {
            Ok(Err(e)) => Err(e),
            _ => Err("the inputs ended".to_owned()),
        },
    }
}

/// Runs the input in `file` once and says what came of it.
pub fn replay(target: Target, file: &Path) -> Result<ExitCode, String> {
    let bytes = fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let shared = Arc::new(Shared::default());
    hear_panics();
    let stop = shared.next();
    let clock = Clock::start();
    let worker = std::thread::spawn({
        let shared = Arc::clone(&shared);
        move || {
            let got = one(target, &text, &stop);
            shared.done.store(true, Ordering::SeqCst);
            got
        }
    });
    let found = match watch(target, &shared, Duration::MAX) {
        End::Kept(kind, detail) => Some((kind.to_owned(), detail)),
        _ => match worker.join() {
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
