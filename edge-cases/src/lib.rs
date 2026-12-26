//! Shared helpers of the edge-case programs: bodies from plain numbers, picks by position, and a
//! driver that runs each case in a process of its own under a time limit and writes one line per
//! case. The expected values are given by the cases and never come from scx.

pub mod drive;
pub mod shapes;

use scx_brep::Brep;

/// Why a step made no body.
#[derive(Debug, Clone)]
pub struct Fail {
    /// The step.
    pub step: String,
    /// scx's error kind (`Refused`, `Unsupported`, `Exhausted`, `Defect` ...), or `Setup` for a
    /// fault of the case itself, `Gap` where scx has no function for it.
    pub kind: String,
    /// The error as scx words it.
    pub text: String,
}

pub type R<T> = Result<T, Fail>;

pub fn setup<T>(text: impl Into<String>) -> R<T> {
    Err(Fail { step: "setup".into(), kind: "Setup".into(), text: text.into() })
}

pub fn gap<T>(text: impl Into<String>) -> R<T> {
    Err(Fail { step: "gap".into(), kind: "Gap".into(), text: text.into() })
}

/// What a case should give, worked out without scx.
#[derive(Clone)]
pub enum Want {
    /// A closed solid.
    Solid {
        volume: f64,
        /// How far the figure itself may be off (0 for a closed form).
        volume_err: f64,
        area: Option<f64>,
        faces: Option<usize>,
        /// Separate solid pieces.
        pieces: Option<usize>,
        /// Whether two pieces may share an edge or a corner in the true result.
        touching: bool,
        /// Whether a refusal is as right as the body: the result touches itself, or its size is
        /// under what the resolution tells apart.
        refusable: bool,
    },
    /// No such solid exists: a refusal is the right answer.
    Refusal,
    /// Nothing is left.
    Empty,
    /// The true result depends on a rule the kernel may choose: a refusal is right, and so is any
    /// body that passes every check.
    Sound,
    /// The volume of another build of the same geometry (a seam elsewhere, another place),
    /// times the factor: a property to hold, not a figure of its own.
    Like(std::sync::Arc<dyn Fn() -> R<Brep> + Send + Sync>, f64),
}

/// The same volume as `other` gives, which scx builds too.
pub fn like(other: impl Fn() -> R<Brep> + Send + Sync + 'static) -> Want {
    Want::Like(std::sync::Arc::new(other), 1.0)
}

pub struct Case {
    pub id: String,
    /// The family the case belongs to.
    pub family: &'static str,
    pub input: String,
    pub want: Want,
    /// Where the expected value comes from.
    pub how: String,
    pub run: Box<dyn Fn() -> R<Brep> + Send + Sync>,
    /// The time limit in seconds.
    pub limit: f64,
}

impl Case {
    pub fn new(
        id: impl Into<String>,
        family: &'static str,
        input: impl Into<String>,
        want: Want,
        how: impl Into<String>,
        run: impl Fn() -> R<Brep> + Send + Sync + 'static,
    ) -> Self {
        Self { id: id.into(), family, input: input.into(), want, how: how.into(), run: Box::new(run), limit: 120.0 }
    }
    pub fn limit(mut self, s: f64) -> Self {
        self.limit = s;
        self
    }
}

/// A closed solid of `volume` (a closed form).
pub fn solid(volume: f64) -> Want {
    Want::Solid { volume, volume_err: 0.0, area: None, faces: None, pieces: Some(1), touching: false, refusable: false }
}

impl Want {
    pub fn area(mut self, a: f64) -> Self {
        if let Want::Solid { area, .. } = &mut self { *area = Some(a); }
        self
    }
    pub fn faces(mut self, n: usize) -> Self {
        if let Want::Solid { faces, .. } = &mut self { *faces = Some(n); }
        self
    }
    pub fn pieces(mut self, n: usize) -> Self {
        if let Want::Solid { pieces, .. } = &mut self { *pieces = Some(n); }
        self
    }
    /// Touches itself, so that a refusal is right too.
    pub fn or_refused(mut self) -> Self {
        if let Want::Solid { refusable, touching, .. } = &mut self { *refusable = true; *touching = true; }
        self
    }
    pub fn any_pieces(mut self) -> Self {
        if let Want::Solid { pieces, .. } = &mut self { *pieces = None; }
        self
    }
    pub fn touching(mut self) -> Self {
        if let Want::Solid { touching, .. } = &mut self { *touching = true; }
        self
    }
    pub fn within(mut self, err: f64) -> Self {
        if let Want::Solid { volume_err, .. } = &mut self { *volume_err = err; }
        self
    }
}

/// Adaptive Simpson quadrature, for expected values without a closed form.
pub fn integral(f: &dyn Fn(f64) -> f64, a: f64, b: f64, tol: f64) -> f64 {
    fn go(f: &dyn Fn(f64) -> f64, a: f64, b: f64, fa: f64, fm: f64, fb: f64, s: f64, tol: f64, depth: u32) -> f64 {
        let m = 0.5 * (a + b);
        let (l, r) = (0.5 * (a + m), 0.5 * (m + b));
        let (fl, fr) = (f(l), f(r));
        let left = (m - a) / 6.0 * (fa + 4.0 * fl + fm);
        let right = (b - m) / 6.0 * (fm + 4.0 * fr + fb);
        let d = left + right - s;
        if depth == 0 || d.abs() <= 15.0 * tol {
            return left + right + d / 15.0;
        }
        go(f, a, m, fa, fl, fm, left, 0.5 * tol, depth - 1) + go(f, m, b, fm, fr, fb, right, 0.5 * tol, depth - 1)
    }
    // 16 panels first, so a narrow feature is not stepped over
    let n = 16;
    let h = (b - a) / n as f64;
    (0..n)
        .map(|i| {
            let (p, q) = (a + h * i as f64, a + h * (i + 1) as f64);
            let (fa, fm, fb) = (f(p), f(0.5 * (p + q)), f(q));
            go(f, p, q, fa, fm, fb, (q - p) / 6.0 * (fa + 4.0 * fm + fb), tol / n as f64, 40)
        })
        .sum()
}
