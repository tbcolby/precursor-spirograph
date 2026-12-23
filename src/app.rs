//! Spirograph shell: keys -> core operations, drawing, nothing else. Curve
//! maths, presets and the incremental pen are in `spirograph-core`.

use gam::GlyphStyle;
use precursor_appkit::keys::Key;
use precursor_appkit::layout::ListState;
use precursor_appkit::screen::{Screen, MARGIN};
use spirograph_core::{Curve, Params, Pen, MAX_SEGMENTS, PRESETS, PREVIEW_SEGMENTS, SEGMENTS_PER_TICK};

#[derive(PartialEq, Eq)]
pub enum Action {
    Stay,
    Leave,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Menu,
    Drawing,
    Gallery,
}

const MENU_ROWS: usize = 6;
const ROW_GALLERY: usize = 5;

pub struct App {
    screen: Screen,
    view: View,
    params: Params,
    menu: ListState,
    gallery: ListState,
    visible: usize,
    pen: Pen,
}

impl App {
    pub fn new(screen: Screen) -> Self {
        let params = PRESETS[0].params;
        let mut app = Self {
            screen,
            view: View::Menu,
            params,
            menu: ListState::default(),
            gallery: ListState::default(),
            visible: 1,
            pen: Pen::new(Curve::new(params, (0, 0), 1)),
        };
        app.restart();
        app
    }

    pub fn screen(&self) -> &Screen { &self.screen }

    /// True while the pen is still moving (the pump runs only then).
    pub fn animating(&self) -> bool { self.view == View::Drawing && !self.pen.done() }

    /// Content area between header and footer, matching `Screen::header`/`footer`.
    fn content(&self) -> (isize, isize) {
        let top = 2 + self.screen.line_height(GlyphStyle::Bold) + 2 + 4;
        let bottom = self.screen.size().y - self.screen.line_height(GlyphStyle::Small) - 2 - 4;
        (top, bottom)
    }

    fn clip(&self) -> ((i32, i32), (i32, i32)) {
        let (top, bottom) = self.content();
        ((0, top as i32), (self.screen.size().x as i32 - 1, bottom as i32))
    }

    fn restart(&mut self) {
        let (top, bottom) = self.content();
        let w = self.screen.size().x as i32 - 2 * MARGIN as i32;
        let area = (MARGIN as i32, top as i32, w, (bottom - top) as i32);
        self.pen = Pen::new(Curve::fitted(self.params, area, MAX_SEGMENTS));
    }

    /// Change a value and draw the new curve from the start.
    fn retune(&mut self, change: impl FnOnce(&mut Params)) {
        let before = self.params;
        change(&mut self.params);
        if self.params != before {
            self.restart();
        }
    }

    /// The whole curve `p`, small, between `top` and `bottom`.
    fn draw_small(&self, p: Params, top: isize, bottom: isize) {
        if bottom - top >= 60 {
            let w = self.screen.size().x as i32 - 2 * MARGIN as i32;
            let area = (MARGIN as i32, top as i32, w, (bottom - top) as i32);
            let c = Curve::fitted(p, area, PREVIEW_SEGMENTS);
            self.screen.lines(c.segments(0..c.len()), self.clip(), 1);
        }
    }

    /// Lists take the rows they need, and the picture gets the rest.
    fn list_bottom(&self, top: isize, bottom: isize, rows: usize) -> isize {
        (top + rows as isize * (self.screen.line_height(GlyphStyle::Regular) + 4)).min(bottom)
    }

    fn start(&mut self, p: Params) {
        self.params = p;
        self.restart();
        self.view = View::Drawing;
    }

    pub fn on_key(&mut self, key: Key) -> Action {
        match self.view {
            View::Menu => return self.menu_key(key),
            View::Drawing => match key {
                Key::Enter => self.restart(),
                Key::Up => self.retune(|p| p.step_small_r(1)),
                Key::Down => self.retune(|p| p.step_small_r(-1)),
                Key::Right => self.retune(|p| p.step_pen_d(1)),
                Key::Left => self.retune(|p| p.step_pen_d(-1)),
                k if k.is_back() => self.view = View::Menu,
                _ => {}
            },
            View::Gallery => match key {
                Key::Up => self.gallery.step_wrapping(-1, PRESETS.len(), self.visible),
                Key::Down => self.gallery.step_wrapping(1, PRESETS.len(), self.visible),
                Key::Enter => self.start(PRESETS[self.gallery.selected].params),
                k if k.is_back() => self.view = View::Menu,
                _ => {}
            },
        }
        Action::Stay
    }

    fn menu_key(&mut self, key: Key) -> Action {
        match key {
            Key::Up => self.menu.step_wrapping(-1, MENU_ROWS, self.visible),
            Key::Down => self.menu.step_wrapping(1, MENU_ROWS, self.visible),
            Key::Left | Key::Right => {
                let d = if key == Key::Left { -1 } else { 1 };
                match self.menu.selected {
                    0 => self.params.toggle_kind(),
                    1 => self.params.step_big_r(d),
                    2 => self.params.step_small_r(d),
                    3 => self.params.step_pen_d(d),
                    _ => {}
                }
            }
            Key::Enter => match self.menu.selected {
                0 => self.params.toggle_kind(),
                ROW_GALLERY => self.view = View::Gallery,
                // Enter on a number draws it too: a row that ignores Enter feels broken.
                _ => self.start(self.params),
            },
            k if k.is_back() => return Action::Leave,
            _ => {}
        }
        Action::Stay
    }

    pub fn on_foreground(&mut self) {
        self.screen.refresh_size();
        if self.view == View::Drawing {
            self.restart();
        }
    }

    /// Reveal the next segments; only those are drawn (no clear, no redraw).
    pub fn on_tick(&mut self) {
        if self.view != View::Drawing {
            return;
        }
        let range = self.pen.advance(SEGMENTS_PER_TICK);
        self.screen.lines(self.pen.curve.segments(range), self.clip(), 1);
        self.screen.flush();
    }

    pub fn draw(&mut self) {
        self.screen.clear();
        let p = self.params;
        match self.view {
            View::Menu => {
                let top = self.screen.header("Spirograph");
                let bottom = self.screen.footer("↑↓ choose · ←→ change · ⏎ go · Backspace leave");
                let items = [
                    format!("Wheel rolls: {}", p.kind.label()),
                    format!("Ring: {}", p.big_r),
                    format!("Wheel: {}", p.small_r),
                    format!("Pen: {}", p.pen_d),
                    "Draw it".to_string(),
                    "Gallery".to_string(),
                ];
                let end = self.list_bottom(top, bottom, items.len());
                self.visible = self.screen.list(top, end, &items, &self.menu);
                self.draw_small(p, end + 6, bottom - 2);
            }
            View::Drawing => {
                let turns = p.period_turns();
                let s = if turns == 1 { "" } else { "s" };
                self.screen.header(&format!("Ring {}, wheel {}, pen {}: {turns} turn{s}", p.big_r, p.small_r, p.pen_d));
                self.screen.footer("↑↓ wheel · ←→ pen · ⏎ draw again · Backspace");
                let drawn = self.pen.drawn();
                self.screen.lines(self.pen.curve.segments(0..drawn), self.clip(), 1);
            }
            View::Gallery => {
                let top = self.screen.header("Gallery");
                let bottom = self.screen.footer("↑↓ choose · ⏎ draw · Backspace back");
                let items: Vec<&str> = PRESETS.iter().map(|pr| pr.name).collect();
                let end = self.list_bottom(top, bottom, items.len());
                self.visible = self.screen.list(top, end, &items, &self.gallery);
                self.draw_small(PRESETS[self.gallery.selected].params, end + 6, bottom - 2);
            }
        }
        self.screen.flush();
    }
}
