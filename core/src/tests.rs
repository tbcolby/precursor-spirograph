use super::*;
use precursor_appkit_core::fixed::TURN;

const C: (i32, i32) = (168, 200);

fn grid() -> impl Iterator<Item = (i32, i32)> {
    (BIG_R_MIN..=BIG_R_MAX).step_by(5).flat_map(|r| (SMALL_R_MIN..=r - STEP).step_by(5).map(move |s| (r, s)))
}

fn reference(p: &Params, c: &Curve, fit: i32, i: usize) -> (f64, f64) {
    let (r, s, d) = (p.big_r as f64, p.small_r as f64, p.pen_d as f64);
    let t = core::f64::consts::TAU * p.period_turns() as f64 * i as f64 / c.len() as f64;
    let scale = fit as f64 / p.extent() as f64;
    let (x, y) = match p.kind {
        Kind::Hypotrochoid => (
            (r - s) * t.cos() + d * ((r - s) / s * t).cos(),
            (r - s) * t.sin() - d * ((r - s) / s * t).sin(),
        ),
        Kind::Epitrochoid => (
            (r + s) * t.cos() - d * ((r + s) / s * t).cos(),
            (r + s) * t.sin() - d * ((r + s) / s * t).sin(),
        ),
    };
    // the app draws it a quarter turn round, pointing up
    (C.0 as f64 + y * scale, C.1 as f64 - x * scale)
}

#[test]
fn audit_type_error_regression_fixed_point_path() {
    // The old fp_div returned i64 from an i32 fn (crate did not compile), and the
    // app passed plain integers where fixed point was expected. Presets must match
    // an f64 reference to a pixel.
    for pr in PRESETS {
        let c = Curve::new(pr.params, C, 140);
        for i in (0..=c.len()).step_by(5) {
            let (x, y) = reference(&pr.params, &c, 140, i);
            let (px, py) = c.point(i);
            assert!(
                (px as f64 - x).abs() <= 1.5 && (py as f64 - y).abs() <= 1.5,
                "{} i={i}: ({px},{py}) vs ({x:.1},{y:.1})",
                pr.name
            );
        }
    }
}

#[test]
fn closes_for_every_reachable_radius_triple() {
    for (r, s) in grid() {
        for kind in [Kind::Hypotrochoid, Kind::Epitrochoid] {
            for d in [PEN_D_MIN, 30, PEN_D_MAX] {
                let c = Curve::new(Params::new(kind, r, s, d), C, 140);
                assert_eq!(c.point(0), c.point(c.len()), "{kind:?} {r}/{s}/{d}");
            }
        }
    }
}

#[test]
fn audit_long_period_curves_are_complete() {
    // R=200, r=195 needs 39 turns; the old 16-turn cap left it open. Here the
    // whole 39-turn curve is sampled within bounds and matches the reference.
    let p = Params::new(Kind::Hypotrochoid, 200, 195, 50);
    assert_eq!(p.period_turns(), 39);
    let c = Curve::new(p, C, 140);
    assert!(c.len() as i32 <= MAX_SEGMENTS);
    for i in (0..=c.len()).step_by(11) {
        let (x, y) = reference(&p, &c, 140, i);
        let (px, py) = c.point(i);
        assert!((px as f64 - x).abs() <= 1.5 && (py as f64 - y).abs() <= 1.5, "i={i}");
    }
}

#[test]
fn period_turns_matches_gcd_rule() {
    assert_eq!(Params::new(Kind::Hypotrochoid, 100, 40, 30).period_turns(), 2);
    assert_eq!(Params::new(Kind::Hypotrochoid, 105, 15, 12).period_turns(), 1);
    assert_eq!(Params::new(Kind::Epitrochoid, 50, 50, 50).period_turns(), 1);
    assert_eq!(gcd(0, 0), 1);
    assert_eq!(gcd(-12, 18), 6);
}

#[test]
fn audit_extent_hypo_uses_r_minus_r_and_epi_fits() {
    // Hypotrochoid reaches exactly (R - r + d); the old code scaled by R + d and drew small.
    let p = Params::new(Kind::Hypotrochoid, 100, 40, 30);
    assert_eq!(p.extent(), 90);
    let c = Curve::new(p, C, 140);
    let reach = (0..=c.len()).map(|i| dist(c.point(i))).fold(0.0f64, f64::max);
    assert!((reach - 140.0).abs() <= 2.0, "reach {reach}");
    // Epitrochoids (old code overflowed: Cardioid reached 210 px) stay inside `fit`.
    for pr in PRESETS {
        let c = Curve::new(pr.params, C, 140);
        for i in 0..=c.len() {
            assert!(dist(c.point(i)) <= 141.5, "{} reaches {}", pr.name, dist(c.point(i)));
        }
    }
    let card = Curve::new(PRESETS.iter().find(|p| p.name == "Cardioid").unwrap().params, C, 140);
    let reach = (0..=card.len()).map(|i| dist(card.point(i))).fold(0.0f64, f64::max);
    assert!((reach - 140.0).abs() <= 2.0, "cardioid reach {reach}");
}

fn dist(p: (i32, i32)) -> f64 { (((p.0 - C.0).pow(2) + (p.1 - C.1).pow(2)) as f64).sqrt() }

#[test]
fn every_reachable_curve_fits_and_stays_smooth() {
    for (r, s) in grid() {
        for kind in [Kind::Hypotrochoid, Kind::Epitrochoid] {
            for d in [PEN_D_MIN, PEN_D_MAX] {
                let p = Params::new(kind, r, s, d);
                let c = Curve::new(p, C, 140);
                assert!((MIN_SEGMENTS..=MAX_SEGMENTS).contains(&(c.len() as i32)));
                for (a, b) in (0..c.len()).map(|i| (c.point(i), c.point(i + 1))) {
                    assert!(dist(a) <= 141.5, "{p:?} out of fit");
                    let seg = (a.0 - b.0).abs().max((a.1 - b.1).abs());
                    assert!(seg <= 16, "{p:?}: {seg}px segment");
                }
            }
        }
    }
}

#[test]
fn audit_lowering_big_r_reclamps_small_r() {
    let mut p = Params::new(Kind::Hypotrochoid, 100, 40, 30);
    for _ in 0..14 {
        p.step_big_r(-1);
        assert!(p.small_r <= p.big_r - STEP && p.small_r >= SMALL_R_MIN, "{p:?}");
    }
    assert_eq!(p.big_r, 30);
    assert_eq!(p.small_r, 25);
    p.step_big_r(-100);
    assert_eq!(p.big_r, BIG_R_MIN);
    assert_eq!(p.small_r, 5);
    p.step_small_r(5);
    assert_eq!(p.small_r, 5);
    // Epitrochoid may reach r == R (Cardioid); switching back to hypo re-clamps.
    let mut e = Params::new(Kind::Epitrochoid, 50, 50, 50);
    assert_eq!(e.small_r, 50);
    e.toggle_kind();
    assert_eq!((e.kind, e.small_r), (Kind::Hypotrochoid, 45));
    p.step_pen_d(100);
    assert_eq!(p.pen_d, PEN_D_MAX);
}

#[test]
fn presets_have_their_named_shapes() {
    // Cusps sit at the full extent: count runs of samples within 3% of it.
    let cusps = |name: &str| {
        let pr = PRESETS.iter().find(|p| p.name == name).unwrap();
        let c = Curve::new(pr.params, C, 140);
        let n = c.len();
        let hot: Vec<bool> = (0..n).map(|i| dist(c.point(i)) > 136.0).collect();
        (0..n).filter(|&i| hot[i] && !hot[(i + n - 1) % n]).count()
    };
    assert_eq!(cusps("Deltoid"), 3);
    assert_eq!(cusps("Astroid"), 4);
    assert_eq!(cusps("Cardioid"), 1);
    let neph = PRESETS.iter().find(|p| p.name == "Nephroid").unwrap().params;
    assert_eq!((neph.big_r, neph.small_r, neph.pen_d), (50, 25, 25));
    assert_eq!(cusps("Nephroid"), 2);
}

#[test]
fn symmetric_under_one_symmetry_rotation() {
    // Classic Star (R'=5, r'=2): the figure has 5-fold symmetry (R' = 5 lobes).
    let p = Params::new(Kind::Hypotrochoid, 100, 40, 30);
    let c = Curve::new(p, C, 140);
    let n = c.len();
    let pts: Vec<(i32, i32)> = (0..n).map(|i| c.point(i)).collect();
    for i in (0..n).step_by(13) {
        let q = fixed::rotate(c.point(i), C, TURN / 5);
        // Samples are a few px apart, so allow the polyline's chord length.
        let near = pts.iter().any(|p| (p.0 - q.0).abs() <= 6 && (p.1 - q.1).abs() <= 6);
        assert!(near, "rotated point {q:?} not on curve");
    }
}

#[test]
fn preset_params_are_valid() {
    for pr in PRESETS {
        let p = pr.params;
        assert_eq!(p, Params::new(p.kind, p.big_r, p.small_r, p.pen_d), "{}", pr.name);
    }
    assert_eq!(Kind::Hypotrochoid.toggle().toggle(), Kind::Hypotrochoid);
}

mod drawing {
    use crate::machine::*;
    use crate::model::*;
    use crate::raster::*;
    use crate::*;
    use precursor_appkit_core::keys::Key;

    const W: i32 = 336;
    const H: i32 = 443;

    fn dark(r: &Raster) -> usize { (0..r.height()).map(|y| r.runs(y).map(|(_, n)| n).sum::<usize>()).sum() }

    /// The pen is where the wheel holds it.
    #[test]
    fn the_wheel_carries_the_pen() {
        for pr in PRESETS {
            let fit = Fit::new(pr.params, W, H);
            let c = fit.curve(pr.params);
            for i in (0..c.len()).step_by(37) {
                let (at, turn) = c.wheel(i);
                let p = fixed::polar(at, (pr.params.pen_d * fit.unit()) >> 8, turn);
                let q = c.point(i);
                assert!((p.0 - q.0).abs() <= 24 && (p.1 - q.1).abs() <= 24, "{} {i}: {p:?} {q:?}", pr.name);
            }
        }
    }

    /// Rolling without slipping: teeth never overlap by more than a sliver.
    #[test]
    fn wheel_and_ring_mesh() {
        for pr in PRESETS {
            let fit = Fit::new(pr.params, W, H);
            let c = fit.curve(pr.params);
            for i in (0..c.len()).step_by(c.len() / 23) {
                let (mut ring, mut wheel) = (Raster::new(W as usize, H as usize), Raster::new(W as usize, H as usize));
                fit.ring(pr.params, &mut ring);
                ring.fill();
                let (at, turn) = c.wheel(i);
                wheel.shape(&fit.teeth(pr.params, at, turn));
                wheel.fill();
                let both = (0..H as usize).flat_map(|y| (0..W as usize).map(move |x| (x, y))).filter(|&(x, y)| ring.dot(x, y) && wheel.dot(x, y)).count();
                assert!(both < 60, "{} at {i}: {both} dots in each other", pr.name);
            }
        }
    }

    #[test]
    fn finished_curves_fit_the_paper() {
        for pr in PRESETS {
            let c = Fit::new(pr.params, W, H).curve(pr.params);
            for i in 0..c.len() {
                let (x, y) = c.point(i);
                assert!(x >= 0 && y >= 0 && x < W * SUB && y < H * SUB, "{}", pr.name);
            }
        }
    }

    fn drawn(m: &mut Model) {
        let mut n = 0;
        while !m.done() {
            m.tick();
            n += 1;
            assert!(n < 700, "too slow");
        }
    }

    #[test]
    fn it_draws_inks_and_goes_on() {
        let mut m = Model::new(W, H + 60, H);
        assert!(m.animating() && m.words());
        let mut r = Raster::new(W as usize, H as usize + 60);
        m.render(&mut r);
        let start = dark(&r);
        drawn(&mut m);
        m.render(&mut r);
        assert!(dark(&r) < start, "the machine is put away");
        assert!(dark(&r) > 8000, "and the drawing inked: {}", dark(&r));
        let first = m.params;
        (0..120).for_each(|_| m.tick());
        assert_eq!(m.layers(), 1, "another one over it");
        assert_eq!(m.params.big_r, first.big_r);
        (0..3000).for_each(|_| m.tick());
        assert_ne!(m.params.big_r * 1000 + m.params.small_r, first.big_r * 1000 + first.small_r);
        assert!(!m.words());
        (0..20_000).for_each(|_| m.tick());
        assert!(!m.animating());
    }

    #[test]
    fn keys_change_the_wheel_and_the_pen() {
        let mut m = Model::new(W, H + 60, H);
        let p = m.params;
        m.on_key(Key::Up);
        assert_eq!(m.params.small_r, p.small_r + 5);
        m.on_key(Key::Left);
        assert_eq!(m.params.pen_d, p.pen_d - 5);
        m.on_key(Key::Char('o'));
        assert_eq!(m.params.kind, p.kind.toggle());
        m.on_key(Key::Char(','));
        assert_eq!(m.params.big_r, p.big_r - 5);
        assert_eq!(m.title(), "Your own");
        m.on_key(Key::Char('n'));
        assert_eq!(m.title(), PRESETS[1].name);
        m.on_key(Key::Enter);
        assert!(m.done(), "no need to wait");
        m.on_key(Key::Enter);
        assert!(!m.done(), "and again");
        assert_eq!(m.on_key(Key::Backspace), Outcome::Leave);
    }

    #[test]
    fn layers_lie_on_top_of_each_other_and_can_be_wiped() {
        let mut m = Model::new(W, H + 60, H);
        let mut r = Raster::new(W as usize, H as usize + 60);
        m.on_key(Key::Enter);
        m.render(&mut r);
        let one = dark(&r);
        m.on_key(Key::Char(' '));
        assert_eq!(m.layers(), 1);
        m.on_key(Key::Up);
        m.on_key(Key::Enter);
        m.render(&mut r);
        assert_ne!(dark(&r), one);
        m.on_key(Key::Char('c'));
        assert_eq!(m.layers(), 0);
        // the same curve twice is nothing at all
        m.on_key(Key::Char(' '));
        m.on_key(Key::Enter);
        m.on_key(Key::Char(' '));
        m.on_key(Key::Enter);
        for _ in 0..40 {
            m.on_key(Key::Char(' '));
        }
        assert!(m.layers() < 100);
    }

    #[test]
    fn every_setting_draws() {
        let mut m = Model::new(W, H + 60, H);
        let mut r = Raster::new(W as usize, H as usize + 60);
        for kind in [Kind::Hypotrochoid, Kind::Epitrochoid] {
            for (b, s, d) in [(200, 195, 100), (10, 5, 100), (200, 5, 5), (10, 10, 100), (200, 200, 100)] {
                m.params = Params::new(kind, b, s, d);
                m.on_key(Key::Right);
                m.on_key(Key::Left);
                for _ in 0..5 {
                    m.tick();
                    m.render(&mut r);
                    assert!(dark(&r) > 100);
                }
            }
        }
    }
}
