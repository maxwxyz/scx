//! The driver. `<program>` runs every case, each in a process of its own under its time limit
//! and 4 GB of memory, and writes `results/<area>.tsv`; `<program> --one ID` runs one here;
//! `<program> --only TEXT` runs those whose id contains TEXT; `--list` names them; `-j N` runs N
//! at a time (3).

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use scx_brep::{Brep, EdgeShape};
use scx_check::{Contacts, ContractError, Finding, Scope, check, contract};
use scx_mass::{RelAccuracy, area, volume};
use scx_num::budget::{Budget, Stop};
use scx_surface::Surface;
use scx_tess::{TessSpec, tessellate};

use crate::shapes::{mm, proving, sampling};
use crate::{Case, Want};

const HEAD: &str = "area\tid\tfamily\tinput\texpected\texpected_from\tactual\tverdict\tseconds\tnote";

struct Read1 {
    volume: Option<f64>,
    area: Option<f64>,
    mesh: Option<f64>,
    faces: usize,
    pieces: usize,
    open_edges: usize,
    /// Whether a face lies on anything but a plane, cylinder, cone, sphere or torus.
    fitted: bool,
    faults: Vec<String>,
    /// What the full check or the contract cannot decide.
    unproved: Vec<String>,
    /// Why the display mesh is refused.
    unmeshed: Option<String>,
    /// The readings that took more than five seconds.
    slow: Vec<String>,
}

fn short(s: &str, n: usize) -> String {
    let s: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= n { s } else { s.chars().take(n).collect::<String>() + " ..." }
}

/// The volume a fine mesh of the body encloses: a second reading of the faces.
fn mesh_volume(b: &Brep) -> Result<f64, String> {
    let chord = (b.span() * 2e-4).max(2e-5);
    let spec = TessSpec::new(mm(chord), b.resolution()).map_err(|e| format!("mesh spec {e:?}"))?;
    let m = tessellate(b, &spec, &mut Budget::unlimited(), &Stop::new()).map_err(|e| format!("mesh {e:?}"))?;
    let Some(o) = m.positions.first().copied() else { return Ok(0.0) };
    Ok(m.triangles
        .iter()
        .map(|t| {
            let [p, q, r] = t.map(|i| m.positions[i as usize] - o);
            p.dot(q.cross(r)) / 6.0
        })
        .sum())
}

fn read(b: &Brep, touching: bool) -> Read1 {
    let acc = RelAccuracy::new(1e-9).expect("accuracy");
    let (mut faults, mut unproved) = (Vec::new(), Vec::new());
    let mut scratch = scx_brep::op::Scratch::new();
    let v = volume(b, acc, &mut scratch, &mut Budget::unlimited(), &Stop::new());
    let a = area(b, acc, &mut scratch, &mut Budget::unlimited(), &Stop::new());
    // a pole's edge, collapsed to its vertex, has one use in a closed body
    let open_edges = b.edges().filter(|e| matches!(e.shape(), EdgeShape::Curve { .. }) && e.fins().len() < 2).count();
    let mut slow = Vec::new();
    let mut long = |what: &str, t: Instant| {
        let s = t.elapsed().as_secs_f64();
        if s > 5.0 { slow.push(format!("{what} took {s:.0} s")); }
    };
    let t = Instant::now();
    let found = proving(|cx| check(b, cx, Scope::Full));
    long("the full check", t);
    match found {
        Ok(f) if f.is_clean() => {}
        Ok(f) => {
            // a body may touch itself in a point (the Boolean's rule BO7): said, and a fault only
            // where the true result does not
            let list: Vec<_> = f.list.iter().filter(|x| !(touching && matches!(x, Finding::VertexNotManifold { .. }))).collect();
            if !list.is_empty() { faults.push(short(&format!("check finds {list:?}"), 260)); }
            if !f.undecided.is_empty() { unproved.push(short(&format!("check undecided: {:?}", f.undecided), 260)); }
        }
        Err(e) => faults.push(short(&format!("check failed: {e:?}"), 200)),
    }
    let how = if touching { Contacts::Radial } else { Contacts::Manifold };
    let t = Instant::now();
    let kept = proving(|cx| contract(b, cx, how));
    long("the contract", t);
    if let Err(e) = kept {
        let text = short(&format!("contract: {e:?}"), 200);
        if matches!(e, ContractError::EdgeUndecided { .. }) || text.contains("Undecided") { unproved.push(text) } else { faults.push(text) }
    }
    let mut unmeshed = None;
    let t = Instant::now();
    let drawn = mesh_volume(b);
    long("the mesh", t);
    let mesh = match drawn {
        Ok(m) => Some(m),
        Err(e) => {
            unmeshed = Some(short(&e, 160));
            None
        }
    };
    if let Err(e) = &v { faults.push(short(&format!("volume: {e:?}"), 160)); }
    Read1 {
        volume: v.ok().map(|e| e.value),
        area: a.ok().map(|e| e.value),
        mesh,
        faces: b.faces().len(),
        pieces: b.regions().filter(|r| r.is_solid()).count(),
        open_edges,
        fitted: b.faces().any(|f| !matches!(f.surface(), Surface::Plane(_) | Surface::Cylinder(_) | Surface::Cone(_) | Surface::Sphere(_) | Surface::Torus(_))),
        faults,
        unproved,
        unmeshed,
        slow,
    }
}

fn wanted(w: &Want) -> String {
    match w {
        Want::Refusal => "no such solid".into(),
        Want::Empty => "nothing left".into(),
        Want::Sound => "a sound body or a refusal".into(),
        Want::Like(_, k) => format!("the volume of the same geometry built the plain way, times {k}"),
        Want::Solid { volume, volume_err, area, faces, pieces, refusable, .. } => {
            let mut s = format!("closed, volume {volume:.9}");
            if *volume_err > 0.0 { s += &format!(" +- {volume_err:.1e}"); }
            if let Some(a) = area { s += &format!(", area {a:.6}"); }
            if let Some(n) = faces { s += &format!(", {n} faces"); }
            if let Some(n) = pieces { s += &format!(", {n} piece(s)"); }
            if *refusable { s += ", or a refusal"; }
            s
        }
    }
}

/// Runs `c` here and gives its line without the area.
fn one(c: &Case) -> String {
    let plain;
    let c = if let Want::Like(other, k) = &c.want {
        let v = other().ok().and_then(|b| read(&b, true).volume);
        let want = match v {
            Some(v) => Want::Solid { volume: v * k, volume_err: 1e-6 * v * k, area: None, faces: None, pieces: None, touching: true, refusable: false },
            None => Want::Sound,
        };
        plain = Case { id: c.id.clone(), family: c.family, input: c.input.clone(), want, how: c.how.clone(), run: Box::new(|| crate::setup("unused")), limit: c.limit };
        return judge(&plain, &c.run);
    } else { c };
    judge(c, &c.run)
}

fn judge(c: &Case, run: &dyn Fn() -> crate::R<Brep>) -> String {
    let t0 = Instant::now();
    let made = run();
    let secs = t0.elapsed().as_secs_f64();
    let (actual, verdict, note) = match (&made, &c.want) {
        (Err(e), _) if e.kind == "Setup" => (String::new(), "case fault", format!("{}: {}", e.step, short(&e.text, 300))),
        (Err(e), _) if e.kind == "Gap" => ("no function for it".into(), "gap", short(&e.text, 300)),
        (Err(e), w) => {
            let got = format!("{} refused, {}", e.step, e.kind);
            let v = match w {
                Want::Refusal | Want::Sound | Want::Solid { refusable: true, .. } => "refused, rightly",
                Want::Empty if e.text.contains("Empty") || e.text.contains("NothingLeft") => "right",
                _ => "refused, though solvable",
            };
            (got, v, short(&e.text, 420))
        }
        (Ok(b), w) => {
            let r = read(b, matches!(w, Want::Solid { touching: true, .. }));
            let num = |x: Option<f64>| x.map_or("?".into(), |v| format!("{v:.9}"));
            let got = format!(
                "{}, volume {}, area {}, {} faces, {} piece(s)",
                if r.open_edges == 0 { "closed" } else { "open" },
                num(r.volume), num(r.area), r.faces, r.pieces
            );
            let mut notes: Vec<String> = r.faults.iter().chain(&r.unmeshed).chain(&r.unproved).chain(&r.slow).cloned().collect();
            // a body that is right, but that the kernel cannot draw or cannot prove
            let sound = if r.unmeshed.is_some() { "right, but no mesh" } else if !r.unproved.is_empty() { "right, but check undecided" } else { "right" };
            let verdict = if r.faces == 0 {
                if matches!(w, Want::Empty) { "right" } else { "wrong result" }
            } else if r.open_edges > 0 {
                notes.insert(0, format!("{} open edges", r.open_edges));
                "open body"
            } else {
                match w {
                    Want::Refusal | Want::Empty => "wrong result",
                    Want::Sound => if r.faults.is_empty() { sound } else { "wrong result" },
                    Want::Like(..) => unreachable!("read before"),
                    Want::Solid { volume, volume_err, area, faces, pieces, .. } => {
                        // a fitted face may lie the resolution off: that much over the whole skin
                        let skin = if r.fitted { r.area.unwrap_or(0.0) * 1e-5 } else { 0.0 };
                        let room = volume_err + skin.max(1e-8 * volume.abs());
                        let dv = r.volume.map_or(f64::INFINITY, |v| (v - volume).abs());
                        let mut bad = false;
                        if dv > room {
                            bad = true;
                            notes.insert(0, format!("volume off by {:+.6e}", r.volume.unwrap_or(f64::NAN) - volume));
                        }
                        if let (Some(m), Some(v)) = (r.mesh, r.volume) {
                            // the mesh is inside its chord bound over the skin
                            let give = r.area.unwrap_or(0.0) * b.span() * 2e-4 + 1e-6;
                            if (m - v).abs() > give {
                                bad = true;
                                notes.push(format!("mesh encloses {m:.6}"));
                            }
                        }
                        if let (Some(a), Some(g)) = (area, r.area) {
                            if (a - g).abs() > 1e-5 * a + volume_err {
                                bad = true;
                                notes.push(format!("area off by {:+.6e}", g - a));
                            }
                        }
                        if pieces.is_some_and(|p| p != r.pieces) {
                            bad = true;
                            notes.push("pieces differ".into());
                        }
                        if faces.is_some_and(|f| f != r.faces) { notes.push("face count differs".into()); }
                        if !r.faults.is_empty() { bad = true; }
                        if bad { "wrong result" } else { sound }
                    }
                }
            };
            (got, verdict, notes.join("; "))
        }
    };
    format!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{}",
        c.id, c.family, c.input, wanted(&c.want), c.how, actual, verdict, secs, note
    )
}

fn child(c: &Case) -> String {
    let me = std::env::current_exe().expect("own path");
    let t0 = Instant::now();
    let mut p = Command::new("sh")
        .arg("-c")
        .arg("ulimit -v 4194304; exec \"$0\" --one \"$1\"")
        .arg(&me)
        .arg(&c.id)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    let (mut o, mut e) = (p.stdout.take().expect("out"), p.stderr.take().expect("err"));
    let (to, te) = (
        std::thread::spawn(move || { let mut s = String::new(); let _ = o.read_to_string(&mut s); s }),
        std::thread::spawn(move || { let mut s = String::new(); let _ = e.read_to_string(&mut s); s }),
    );
    let limit = Duration::from_secs_f64(c.limit);
    let status = loop {
        if let Ok(Some(s)) = p.try_wait() { break Some(s); }
        if t0.elapsed() > limit {
            let _ = p.kill();
            let _ = p.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(4));
    };
    let (out, err) = (to.join().unwrap_or_default(), te.join().unwrap_or_default());
    let line = |actual: &str, verdict: &str, note: String| {
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{}",
            c.id, c.family, c.input, wanted(&c.want), c.how, actual, verdict, t0.elapsed().as_secs_f64(), note
        )
    };
    match status {
        None => line("", "too slow", format!("stopped after {} s", c.limit)),
        Some(s) => out
            .lines()
            .rev()
            .find_map(|l| l.strip_prefix("@@").map(str::to_owned))
            .unwrap_or_else(|| line("", "panic", format!("{s}: {}", short(&err, 300)))),
    }
}

/// The command line of an area's program.
pub fn main(area: &str, cases: Vec<Case>) {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let mut ids: Vec<&str> = cases.iter().map(|c| c.id.as_str()).collect();
    ids.sort_unstable();
    if let Some(w) = ids.windows(2).find(|w| w[0] == w[1]) {
        panic!("two cases named {}", w[0]);
    }
    if args.iter().any(|a| a == "--list") {
        for c in &cases { println!("{}\t{}\t{}", c.id, c.family, c.input); }
        return;
    }
    if let Some(id) = value("--one") {
        let c = cases.iter().find(|c| c.id == id).expect("no such case");
        println!("@@{}", one(c));
        return;
    }
    let area = if sampling() { format!("{area}-sample") } else { area.to_owned() };
    let only = value("--only");
    let picked: Vec<&Case> = cases.iter().filter(|c| only.as_ref().is_none_or(|o| c.id.contains(o.as_str()))).collect();
    let jobs: usize = value("-j").and_then(|j| j.parse().ok()).unwrap_or(3);
    let (next, lines) = (AtomicUsize::new(0), Mutex::new(vec![String::new(); picked.len()]));
    std::thread::scope(|s| {
        for _ in 0..jobs.min(picked.len()) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(c) = picked.get(i) else { return };
                let l = format!("{area}\t{}", child(c));
                lines.lock().expect("lines")[i] = l;
            });
        }
    });
    let lines = lines.into_inner().expect("lines");
    let mut count = std::collections::BTreeMap::<String, usize>::new();
    for l in &lines { *count.entry(l.split('\t').nth(7).unwrap_or("?").to_owned()).or_default() += 1; }
    if only.is_none() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/results");
        let _ = std::fs::create_dir_all(dir);
        let mut f = std::fs::File::create(format!("{dir}/{area}.tsv")).expect("result file");
        writeln!(f, "{HEAD}\n{}", lines.join("\n")).expect("write");
    }
    for l in &lines {
        let c: Vec<&str> = l.split('\t').collect();
        if c.len() > 9 && (only.is_some() || c[7] != "right" && c[7] != "refused, rightly" || c[9].contains("differs")) {
            println!("[{}] {} | {} | want {} | got {} | {}s | {}", c[7], c[1], c[3], c[4], c[6], c[8], short(c[9], 330));
        }
    }
    println!("{} cases: {count:?}", lines.len());
}
