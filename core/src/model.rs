//! What is on the paper, what the pen is doing, and what the keys do.

use precursor_appkit_core::keys::Key;

use crate::machine::Fit;
use crate::raster::Raster;
use crate::{Curve, Params, PRESETS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Stay,
    Leave,
}

/// Points of the curve in the first step, and steps until the pen is a step's
/// worth faster: slow enough at first to see how it works.
const SLOW: usize = 6;
const GAIN: usize = 5;
/// A drawing takes no more steps than this once the pen has its full speed.
const STEPS: usize = 160;
/// Steps without a key before a finished drawing is followed by another, before
/// the words go, and before everything rests.
const LOOK: u32 = 45;
const QUIET: u32 = 60;
const REST: u32 = 9000;

pub struct Model {
    pub params: Params,
    preset: usize,
    size: (i32, i32),
    fit: Fit,
    curve: Curve,
    /// Points drawn, and steps it took.
    drawn: usize,
    steps: usize,
    /// Finished drawings, inked, and how many.
    paper: Raster,
    layers: u32,
    /// The line of the pen so far.
    trace: Raster,
    /// Ink the finished drawing, or leave the line?
    pub inked: bool,
    quiet: u32,
    /// Steps since the drawing was finished.
    dry: u32,
}

impl Model {
    /// Paper of `w` by `h` pixels, of which the upper `fit` are free of words.
    pub fn new(w: i32, h: i32, fit: i32) -> Self {
        let params = PRESETS[0].params;
        let paper = Raster::new(w.max(1) as usize, h.max(1) as usize);
        let scale = Fit::new(params, w, fit);
        Self {
            params,
            preset: 0,
            size: (w, fit),
            fit: scale,
            curve: scale.curve(params),
            drawn: 0,
            steps: 0,
            trace: paper.clone(),
            paper,
            layers: 0,
            inked: true,
            quiet: 0,
            dry: 0,
        }
    }

    pub fn done(&self) -> bool { self.drawn >= self.curve.len() }

    pub fn layers(&self) -> u32 { self.layers }

    pub fn animating(&self) -> bool { !self.done() || self.quiet < REST }

    /// Show the words along the bottom? They go when nobody has pressed a key for a while.
    pub fn words(&self) -> bool { self.quiet < QUIET }

    pub fn title(&self) -> &'static str { PRESETS.iter().find(|p| p.params == self.params).map_or("Your own", |p| p.name) }

    /// Put the pen back to the start.
    fn restart(&mut self) {
        if self.layers == 0 || !self.fit.holds(self.params) {
            self.fit = Fit::new(self.params, self.size.0, self.size.1);
        }
        self.curve = self.fit.curve(self.params);
        (self.drawn, self.steps, self.dry) = (0, 0, 0);
        self.trace.clear();
    }

    /// Let the pen go on for `n` points.
    fn draw(&mut self, n: usize) {
        let end = (self.drawn + n).min(self.curve.len());
        let mut from = self.curve.point(self.drawn);
        for i in self.drawn + 1..=end {
            let to = self.curve.point(i);
            self.trace.line(from, to, true);
            from = to;
        }
        self.drawn = end;
    }

    /// One step. True if there is something new to see.
    pub fn tick(&mut self) {
        self.quiet = self.quiet.saturating_add(1);
        if !self.done() {
            self.steps += 1;
            self.draw((SLOW * (1 + self.steps / GAIN)).min((self.curve.len() / STEPS).max(SLOW * 4)));
            return;
        }
        self.dry += 1;
        if self.quiet >= LOOK && self.dry >= LOOK && self.quiet < REST {
            if self.layers == 0 {
                // The same wheel with the pen closer in or further out goes well with it.
                self.keep();
                let out = if self.params.pen_d > 40 { -5 } else { 5 };
                self.params.step_pen_d(out);
            } else {
                self.wipe();
                self.preset = (self.preset + 1) % PRESETS.len();
                self.params = PRESETS[self.preset].params;
            }
            self.restart();
        }
    }

    /// The drawing, filled: dark wherever the curve has gone round an odd number of times.
    fn ink(&self, out: &mut Raster) {
        out.clear();
        let mut from = self.curve.point(0);
        for i in 1..=self.curve.len() {
            let to = self.curve.point(i);
            out.edge(from, to);
            from = to;
        }
        out.fill();
    }

    fn finish(&mut self) { self.draw(usize::MAX - self.drawn); }

    /// Leave the finished drawing on the paper.
    fn keep(&mut self) {
        self.finish();
        if self.inked {
            let mut ink = Raster::new(self.paper.width(), self.paper.height());
            self.ink(&mut ink);
            self.paper.flip(&ink);
        } else {
            self.paper.flip(&self.trace);
        }
        self.layers += 1;
    }

    fn wipe(&mut self) {
        self.paper.clear();
        self.layers = 0;
    }

    pub fn render(&self, out: &mut Raster) {
        if self.done() {
            if self.inked {
                self.ink(out);
            } else {
                out.clone_from(&self.trace);
            }
        } else {
            out.clear();
            self.fit.ring(self.params, out);
            self.fit.wheel(self.params, self.curve.wheel(self.drawn), out);
            out.fill();
            out.flip(&self.trace);
        }
        out.flip(&self.paper);
    }

    fn change(&mut self, to: impl FnOnce(&mut Params)) {
        let before = self.params;
        to(&mut self.params);
        if self.params != before {
            self.restart();
        }
    }

    pub fn on_key(&mut self, key: Key) -> Outcome {
        self.quiet = 0;
        match key {
            Key::Up => self.change(|p| p.step_small_r(1)),
            Key::Down => self.change(|p| p.step_small_r(-1)),
            Key::Right => self.change(|p| p.step_pen_d(1)),
            Key::Left => self.change(|p| p.step_pen_d(-1)),
            Key::Char('.' | '>' | '+') => self.change(|p| p.step_big_r(1)),
            Key::Char(',' | '<' | '-') => self.change(|p| p.step_big_r(-1)),
            Key::Char('o' | 'O') => self.change(Params::toggle_kind),
            Key::Char('n' | 'N' | 'p' | 'P') => {
                let back = matches!(key, Key::Char('p' | 'P'));
                self.preset = (self.preset + if back { PRESETS.len() - 1 } else { 1 }) % PRESETS.len();
                self.params = PRESETS[self.preset].params;
                self.restart();
            }
            Key::Enter if self.done() => self.restart(),
            Key::Enter => self.finish(),
            Key::Char(' ') => {
                self.keep();
                self.restart();
            }
            Key::Char('c' | 'C') => {
                self.wipe();
                self.restart();
            }
            Key::Char('f' | 'F') => self.inked = !self.inked,
            k if k.is_back() => return Outcome::Leave,
            _ => {}
        }
        Outcome::Stay
    }
}
