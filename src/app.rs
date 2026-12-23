//! Spirograph shell: keys -> core operations, and drawing: the paper over the
//! whole screen, and words along the bottom while somebody is there to read them.

use gam::menu::{PixelColor, Point};
use gam::GlyphStyle;
use precursor_appkit::keys::Key;
use precursor_appkit::screen::{Screen, MARGIN};
use spirograph_core::model::{Model, Outcome};
use spirograph_core::raster::Raster;
use spirograph_core::Kind;

/// Height of the words along the bottom.
const WORDS: isize = 78;

#[derive(PartialEq, Eq)]
pub enum Action {
    Stay,
    Leave,
}

pub struct App {
    screen: Screen,
    model: Model,
    picture: Raster,
    /// The picture as it is on the screen, and how many rows of it.
    shown: Raster,
    shown_rows: isize,
}

impl App {
    pub fn new(screen: Screen) -> Self {
        let size = screen.size();
        let model = Model::new(size.x as i32, size.y as i32, (size.y - WORDS) as i32);
        let picture = Raster::new(size.x as usize, size.y as usize);
        Self { screen, model, picture, shown: Raster::default(), shown_rows: 0 }
    }

    pub fn screen(&self) -> &Screen { &self.screen }

    /// The pump runs only while the pen moves, or will again in a moment.
    pub fn animating(&self) -> bool { self.model.animating() }

    pub fn on_key(&mut self, key: Key) -> Action {
        match self.model.on_key(key) {
            Outcome::Leave => Action::Leave,
            Outcome::Stay => Action::Stay,
        }
    }

    pub fn on_foreground(&mut self) {
        self.screen.refresh_size();
        self.draw();
    }

    pub fn on_tick(&mut self) {
        let (moving, layers) = (!self.model.done(), self.model.layers());
        self.model.tick();
        // The words change when a drawing is finished or another one starts.
        if self.rows() != self.shown_rows || moving == self.model.done() || layers != self.model.layers() {
            self.draw();
        } else if moving {
            self.draw_changes();
        }
    }

    /// Rows of the picture that can be seen.
    fn rows(&self) -> isize { self.screen.size().y - if self.model.words() { WORDS } else { 0 } }

    /// Runs of dots in row `y` as rectangles.
    fn run(y: usize) -> impl Fn((usize, usize)) -> (Point, Point) {
        move |(x, n)| (Point::new(x as isize, y as isize), Point::new((x + n) as isize - 1, y as isize))
    }

    pub fn draw(&mut self) {
        self.screen.clear();
        self.model.render(&mut self.picture);
        let rows = self.rows();
        for y in 0..(rows as usize).min(self.picture.height()) {
            self.screen.fill_rects(self.picture.runs(y).map(Self::run(y)), PixelColor::Dark);
        }
        if self.model.words() {
            self.draw_words(rows);
        }
        self.screen.flush();
        self.shown.clone_from(&self.picture);
        self.shown_rows = rows;
    }

    /// Only what is different from the last frame.
    fn draw_changes(&mut self) {
        self.model.render(&mut self.picture);
        for y in 0..(self.shown_rows as usize).min(self.picture.height()) {
            for (dark, ink) in [(false, PixelColor::Light), (true, PixelColor::Dark)] {
                self.screen.fill_rects(self.picture.new_runs(&self.shown, y, dark).map(Self::run(y)), ink);
            }
        }
        self.screen.flush();
        self.shown.clone_from(&self.picture);
    }

    fn draw_words(&self, top: isize) {
        let (size, m) = (self.screen.size(), &self.model);
        self.screen.line(Point::new(0, top), Point::new(size.x - 1, top));
        let line = |y: isize, style, text: &str| {
            self.screen.text_in(Point::new(MARGIN, top + y), Point::new(size.x - MARGIN, top + y + 17), style, text);
        };
        self.screen.text_in(Point::new(MARGIN, top + 4), Point::new(170, top + 22), GlyphStyle::Bold, m.title());
        let p = m.params;
        let turns = match p.period_turns() {
            1 => "once round".to_string(),
            n => format!("{n} times round"),
        };
        self.screen.text_right(Point::new(size.x - MARGIN, top + 6), 160, GlyphStyle::Small, &turns);
        let side = if p.kind == Kind::Hypotrochoid { "inside" } else { "outside" };
        line(23, GlyphStyle::Small, &format!("Ring {}, wheel {} {side}, pen {} out", p.big_r, p.small_r, p.pen_d));
        let enter = if m.done() { "⏎ again" } else { "⏎ finish" };
        line(43, GlyphStyle::Small, &format!("↑↓ wheel · ←→ pen · , . ring · o in or out · {enter}"));
        let clean = if m.layers() > 0 { "c clean sheet" } else { "f line or ink" };
        line(60, GlyphStyle::Small, &format!("n next · space draw over it · {clean} · Backspace leave"));
    }
}
