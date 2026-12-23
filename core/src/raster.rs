//! A one-bit picture filled by parity: a dot is dark when an odd number of
//! shapes cover it.
//!
//! Every edge flips one bit in each row it crosses, and one sweep along the rows
//! turns those marks into filled shapes, however many there are.

/// Units per pixel of the points given to [`Raster::edge`].
pub const SUB: i32 = 16;

/// Dots by rows, 32 to a word, the first in the lowest bit.
#[derive(Default, Clone, PartialEq, Eq, Debug)]
pub struct Raster {
    w: usize,
    h: usize,
    stride: usize,
    bits: Vec<u32>,
}

impl Raster {
    pub fn new(w: usize, h: usize) -> Self {
        let stride = w.div_ceil(32);
        Self { w, h, stride, bits: vec![0; stride * h] }
    }

    pub fn width(&self) -> usize { self.w }
    pub fn height(&self) -> usize { self.h }
    pub fn clear(&mut self) { self.bits.fill(0); }
    pub fn dot(&self, x: usize, y: usize) -> bool { self.bits[y * self.stride + x / 32] >> (x % 32) & 1 == 1 }

    /// Mark one edge of a closed shape, in 1/16 pixels. Points may lie outside.
    pub fn edge(&mut self, a: (i32, i32), b: (i32, i32)) {
        let (a, b) = if a.1 <= b.1 { (a, b) } else { (b, a) };
        // The rows whose middle is between the ends: the lower end counts, the upper doesn't.
        let first = |y: i32| (y + SUB / 2 - 1).div_euclid(SUB).clamp(0, self.h as i32);
        let (y0, y1) = (first(a.1), first(b.1));
        if y0 >= y1 {
            return;
        }
        let slope = ((b.0 - a.0) << 14) / (b.1 - a.1);
        let mut x = (y0 * SUB + SUB / 2 - a.1) * slope;
        // The first pixel whose middle is at or right of the edge.
        let left = a.0 + SUB / 2 - 1;
        let mut row = y0 as usize * self.stride;
        for _ in y0..y1 {
            let px = ((left + (x >> 14)) >> 4).max(0) as usize;
            if px < self.w {
                self.bits[row + px / 32] ^= 1 << (px % 32);
            }
            x += slope * SUB;
            row += self.stride;
        }
    }

    /// Mark a closed shape.
    pub fn shape(&mut self, points: &[(i32, i32)]) {
        let mut from = points[points.len() - 1];
        for &p in points {
            self.edge(from, p);
            from = p;
        }
    }

    /// Turn the marks into filled shapes.
    pub fn fill(&mut self) {
        let last = if self.w % 32 == 0 { !0 } else { (1 << (self.w % 32)) - 1 };
        for row in self.bits.chunks_exact_mut(self.stride) {
            let mut carry = 0u32;
            for v in row.iter_mut() {
                *v ^= *v << 1;
                *v ^= *v << 2;
                *v ^= *v << 4;
                *v ^= *v << 8;
                *v ^= *v << 16;
                *v ^= carry;
                carry = ((*v as i32) >> 31) as u32;
            }
            row[self.stride - 1] &= last;
        }
    }

    /// Flip what `over` covers.
    pub fn flip(&mut self, over: &Raster) {
        self.bits.iter_mut().zip(&over.bits).for_each(|(a, b)| *a ^= b);
    }

    /// A line of dots, dark or light, between points in 1/16 pixels.
    pub fn line(&mut self, a: (i32, i32), b: (i32, i32), dark: bool) {
        let px = |p: (i32, i32)| (p.0.div_euclid(SUB), p.1.div_euclid(SUB));
        // The same dots whichever end comes first.
        let (a, b) = if px(a) <= px(b) { (px(a), px(b)) } else { (px(b), px(a)) };
        let (w, h) = (self.w as i32, self.h as i32);
        if a.0.max(b.0) < 0 || a.1.max(b.1) < 0 || a.0.min(b.0) >= w || a.1.min(b.1) >= h {
            return;
        }
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let n = dx.abs().max(dy.abs()).max(1);
        let (sx, sy) = ((dx << 15) / n, (dy << 15) / n);
        let (mut x, mut y) = ((a.0 << 15) + (1 << 14), (a.1 << 15) + (1 << 14));
        for _ in 0..=n {
            let (cx, cy) = (x >> 15, y >> 15);
            if cx >= 0 && cy >= 0 && cx < w && cy < h {
                let (i, m) = (cy as usize * self.stride + cx as usize / 32, 1 << (cx % 32));
                if dark {
                    self.bits[i] |= m
                } else {
                    self.bits[i] &= !m
                }
            }
            x += sx;
            y += sy;
        }
    }

    /// Runs `(x, length)` of row `y` that are dark (or light) here and weren't in `old`.
    pub fn new_runs<'a>(&'a self, old: &'a Raster, y: usize, dark: bool) -> Runs<impl Fn(usize) -> u32 + 'a> {
        let same = old.bits.len() == self.bits.len();
        let flip = if dark { 0 } else { !0 };
        let at = y * self.stride;
        let word = move |i: usize| {
            let was = if same { old.bits[at + i] } else { 0 };
            (self.bits[at + i] ^ flip) & (self.bits[at + i] ^ was)
        };
        Runs { word, stride: self.stride, x: 0 }
    }

    /// Dark runs of row `y`.
    pub fn runs(&self, y: usize) -> Runs<impl Fn(usize) -> u32 + '_> {
        Runs { word: move |i| self.bits[y * self.stride + i], stride: self.stride, x: 0 }
    }
}

/// Runs of set bits in a row of words, as `(x, length)`.
pub struct Runs<F> {
    word: F,
    stride: usize,
    x: usize,
}

impl<F: Fn(usize) -> u32> Runs<F> {
    fn seek(&self, x: usize, flip: u32) -> usize {
        let (mut i, mut keep) = (x / 32, !0u32 << (x % 32));
        while i < self.stride {
            let v = ((self.word)(i) ^ flip) & keep;
            if v != 0 {
                return i * 32 + v.trailing_zeros() as usize;
            }
            (i, keep) = (i + 1, !0);
        }
        self.stride * 32
    }
}

impl<F: Fn(usize) -> u32> Iterator for Runs<F> {
    type Item = (usize, usize);

    fn next(&mut self) -> Option<(usize, usize)> {
        let start = self.seek(self.x, 0);
        if start >= self.stride * 32 {
            return None;
        }
        self.x = self.seek(start, !0);
        Some((start, self.x - start))
    }
}
