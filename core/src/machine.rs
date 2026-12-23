//! The toy itself: a ring and a wheel with teeth, at the size of the paper.
//! Points are in 1/16 pixels.

use precursor_appkit_core::fixed::{polar, step_angle, QUARTER, TURN};

use crate::raster::{Raster, SUB};
use crate::{Curve, Kind, Params};

type Pt = (i32, i32);

/// How high a tooth is, from its foot to its tip.
const TOOTH: i32 = 4 * SUB;

/// The scale of a drawing and where its middle is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fit {
    /// Pixels per unit of the ring, in 1/4096 (1/16 pixels, 8 bits after the point).
    unit: i32,
    mid: Pt,
    size: Pt,
}

/// Half of the room that ring, wheel and drawing need.
fn need(p: Params) -> i32 {
    p.extent().max(match p.kind {
        Kind::Hypotrochoid => p.big_r,
        Kind::Epitrochoid => p.big_r + 2 * p.small_r,
    })
}

impl Fit {
    /// As large as ring and drawing fit into `w` by `h` pixels.
    pub fn new(p: Params, w: i32, h: i32) -> Self {
        let room = w.min(h) / 2 - 5;
        Self { unit: ((room * SUB) << 8) / need(p), mid: (w * SUB / 2, h * SUB / 2), size: (w * SUB, h * SUB) }
    }

    pub fn unit(&self) -> i32 { self.unit }

    /// The scale of the first drawing on a sheet serves for the next, if it fits.
    pub fn holds(&self, p: Params) -> bool { (need(p) * self.unit) >> 8 <= self.size.0.min(self.size.1) / 2 }

    fn len(&self, units: i32) -> i32 { (units * self.unit) >> 8 }

    pub fn curve(&self, p: Params) -> Curve { Curve::new(p, self.mid, self.len(p.extent())) }

    /// A toothed edge: `n` teeth on radius `r`, a tooth (or with `gap` the space
    /// between two) at `turn`.
    fn gear(&self, at: Pt, r: i32, n: i32, turn: i32, gap: bool) -> Vec<Pt> {
        let half = if gap { TURN / (2 * n) } else { 0 };
        let wide = TURN / n;
        let mut out = Vec::with_capacity(4 * n as usize);
        for k in 0..n {
            let a = turn + half + step_angle(k, n);
            for (side, far) in [(-9, -1), (-5, 1), (5, 1), (9, -1)] {
                out.push(polar(at, r + far * TOOTH / 2, a + side * wide / 32));
            }
        }
        out
    }

    /// Teeth on a circle of `units`: three for every five, so any two mesh.
    fn count(units: i32) -> i32 { (units * 3 / 5).max(3) }

    /// The ring, to be filled. A wheel inside runs in a hole in a plate, a wheel
    /// outside round a disc.
    pub fn ring(&self, p: Params, out: &mut Raster) {
        let r = self.len(p.big_r);
        let inside = p.kind == Kind::Hypotrochoid;
        // The teeth of a hole point inwards: they are the gaps of a disc.
        out.shape(&self.gear(self.mid, r, Self::count(p.big_r), -QUARTER, inside));
        if inside {
            let far = 4 * self.size.1;
            out.shape(&[(-far, -far), (far, -far), (far, far), (-far, far)]);
        } else {
            out.shape(&self.circle(self.mid, (r - 9 * SUB).max(SUB)));
        }
    }

    /// The edge of the wheel, with a gap where the pen points.
    pub fn teeth(&self, p: Params, at: Pt, turn: i32) -> Vec<Pt> {
        self.gear(at, self.len(p.small_r), Self::count(p.small_r), turn, true)
    }

    fn circle(&self, at: Pt, r: i32) -> Vec<Pt> {
        let n = if r < 10 * SUB { 12 } else { 40 };
        (0..n).map(|k| polar(at, r, step_angle(k, n))).collect()
    }

    /// The wheel with its holes, the arm and the pen, to be filled.
    pub fn wheel(&self, p: Params, (at, turn): (Pt, i32), out: &mut Raster) {
        let r = self.len(p.small_r);
        out.shape(&self.teeth(p, at, turn));
        let inner = r - TOOTH;
        if inner > 2 * SUB {
            out.shape(&self.circle(at, inner));
        }
        // An arm from the middle to the pen, which may lie outside the wheel.
        let d = self.len(p.pen_d);
        let side = |v: i32, s: i32| polar(polar(at, v, turn), s * SUB, turn + QUARTER);
        out.shape(&[side(0, -1), side(d, -1), side(d, 1), side(0, 1)]);
        out.shape(&self.circle(at, 3 * SUB));
        // Holes for other pens, as on the real ones.
        for k in 1..4 {
            let hole = r * (5 - k) / 6;
            if r > 24 * SUB {
                out.shape(&self.circle(polar(at, hole, turn + k * TURN / 4), 3 * SUB));
            }
        }
        out.shape(&self.circle(polar(at, d, turn), 5 * SUB));
        out.shape(&self.circle(polar(at, d, turn), 3 * SUB));
    }
}
