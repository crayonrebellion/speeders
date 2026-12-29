//! The menus, and the signs in front of the race. All menu sizes are for a window of 1280 x 860 points and multiply by `k`.

use crate::effects::place;
use crate::garage::{COLORS, Pattern, Ride, Topper};
use crate::icons::{Pen, pen};
use crate::look::{self, BLACK, GREEN, INK, RED, SOFT, Type, WHITE, YELLOW, blend, clock, letters, ordinal, paint, split};
use crate::palette::palette;
use crate::session::{Capture, Message, Phase, Session, Tab};
use crate::settings::{Action, Player, Role};
use crate::shapes::{Rgb, hex};
use crate::update::Step;
use egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use egui::text_edit::TextEditState;
use egui::{Align2, Color32, CornerRadius, CursorIcon, Frame, Galley, Id, Margin, Pos2, Rect, Response, Role as Kind, Sense, Shadow, Shape, Stroke, StrokeKind, TextEdit, TextureId, Ui, Vec2, WidgetInfo, pos2, vec2};
use glam::Vec3;
use speeders_rules::{Biome, CARS, CarKind, Phase as RacePhase, Power, RaceId};
use std::f32::consts::TAU;
use std::sync::Arc;
use winit::keyboard::KeyCode;

/// A request from the interface to the window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wish {
    FullScreen,
    Quit,
}

/// Prepares the fonts and the colors of the interface.
pub fn prepare(ctx: &egui::Context) {
    ctx.set_fonts(look::fonts());
    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|style| {
        style.visuals.selection.bg_fill = paint(YELLOW, 0.6);
        style.visuals.selection.stroke = Stroke::new(1.0, paint(INK, 1.0));
        style.visuals.text_cursor.stroke = Stroke::new(2.0, paint(INK, 1.0));
        style.interaction.selectable_labels = false;
    });
}

/// Runs the interface for one picture. `room` is the picture of the cars in the garage.
pub fn run(ctx: &egui::Context, input: egui::RawInput, session: &mut Session, room: TextureId) -> (egui::FullOutput, Option<Wish>) {
    let mut wish = None;
    // The text field of the last name goes away, so the next change starts with a new field.
    for player in (0..CARS).filter(|player| session.naming != Some(*player)) {
        ctx.data_mut(|data| data.remove::<TextEditState>(Id::unique(("name", player))));
    }
    let output = ctx.run_ui(input, |ui| {
        let area = ui.max_rect();
        let mut kit = Kit { ui, k: look::scale(area.width(), area.height()), area, room, wish: None };
        kit.show(session);
        wish = kit.wish.or(wish);
    });
    (output, wish)
}

/// The horizontal place of a text at a point.
#[derive(Clone, Copy)]
enum Side {
    Left,
    Center,
    Right,
}

struct Kit<'a> {
    ui: &'a mut Ui,
    k: f32,
    area: Rect,
    room: TextureId,
    wish: Option<Wish>,
}

fn spot(rect: Rect, x: f32, y: f32) -> Pos2 {
    pos2(rect.left() + rect.width() * x, rect.top() + rect.height() * y)
}

impl Kit<'_> {
    fn show(&mut self, session: &mut Session) {
        match session.phase {
            Phase::Players => {
                self.players(session);
                if let Some(step) = session.update() {
                    self.update(session, step);
                }
            }
            Phase::Garage(player) => self.garage(session, player),
            Phase::Biome => self.biome(session),
            Phase::Racing => self.race(session),
            Phase::Paused => {
                self.race(session);
                self.pause(session);
            }
            Phase::Results => self.results(session),
        }
    }

    // Texts

    fn layout(&self, text: &str, kind: Type, size: f32) -> Arc<Galley> {
        self.ui.painter().layout_no_wrap(text.into(), kind.font(size), Color32::PLACEHOLDER)
    }

    fn width(&self, text: &str, kind: Type, size: f32) -> f32 {
        self.layout(text, kind, size).size().x
    }

    /// The distance from the top of a line of text to the center of its capital letters.
    fn capital_center(galley: &Galley, kind: Type, size: f32) -> f32 {
        let baseline = galley.rows.first().map_or(0.0, |row| row.pos.y + row.glyphs.first().map_or(0.0, |g| g.pos.y));
        baseline - kind.font(size).size * kind.capital() / 2.0
    }

    /// Draws one line of text. The point is at the center of the capital letters. Returns the width.
    fn text(&self, at: Pos2, side: Side, text: &str, kind: Type, size: f32, color: Color32) -> f32 {
        let galley = self.layout(text, kind, size);
        let width = galley.size().x;
        let x = at.x - match side { Side::Left => 0.0, Side::Center => width / 2.0, Side::Right => width };
        self.ui.painter().galley(pos2(x, at.y - Self::capital_center(&galley, kind, size)), galley, color);
        width
    }

    /// Light text with a dark edge, for a place in front of the race.
    #[allow(clippy::too_many_arguments)]
    fn bold_text(&self, at: Pos2, side: Side, text: &str, kind: Type, size: f32, color: Rgb, opacity: f32) -> f32 {
        let edge = (size * 0.055).max(1.0);
        for i in 0..16 {
            self.text(at + Vec2::angled(TAU * i as f32 / 16.0) * edge, side, text, kind, size, paint(INK, 0.4 * opacity));
        }
        self.text(at, side, text, kind, size, paint(color, opacity))
    }

    fn paragraph(&self, at: Pos2, text: &str, size: f32, width: f32, color: Color32, is_center: bool) {
        let mut job = LayoutJob::default();
        job.wrap.max_width = width;
        if is_center {
            job.halign = egui::Align::Center;
        }
        job.append(text, 0.0, TextFormat { line_height: Some(size * 1.45), ..TextFormat::simple(Type::Body.font(size), color) });
        let galley = self.ui.painter().layout_job(job);
        self.ui.painter().galley(at, galley, color);
    }

    /// The largest size that is not more than `size` and that keeps the text in the width.
    fn fitted(&self, text: &str, kind: Type, size: f32, width: f32) -> f32 {
        size * (width / self.width(text, kind, size).max(1.0)).min(1.0)
    }

    // Shapes

    fn fill(&self, rect: Rect, radius: f32, color: Color32) {
        self.ui.painter().rect_filled(rect, CornerRadius::from(radius), color);
    }

    fn frame(&self, rect: Rect, radius: f32, width: f32, color: Color32) {
        self.ui.painter().rect_stroke(rect, CornerRadius::from(radius), Stroke::new(width, color), StrokeKind::Inside);
    }

    fn pen(&self, center: Pos2, size: f32, color: Color32) -> Pen<'_> {
        pen(self.ui.painter(), center, size, color)
    }

    fn shade(&self, opacity: f32) {
        self.fill(self.area, 0.0, paint(BLACK, opacity));
    }

    /// A road sign: a metal plate with a line near its edge.
    fn sign(&self, rect: Rect, color: Rgb, line: Rgb) {
        let k = self.k;
        let shadow = Shadow { offset: [0, (7.0 * k) as i8], blur: (26.0 * k) as u8, spread: 0, color: paint(BLACK, 0.4) };
        self.ui.painter().add(shadow.as_shape(rect, CornerRadius::from(16.0 * k)));
        self.fill(rect, 16.0 * k, paint(color, 1.0));
        self.frame(rect.shrink(5.0 * k), 12.0 * k, 3.0 * k, paint(line, 1.0));
    }

    // Controls

    /// Makes an area that the player can click.
    fn button(&self, rect: Rect, name: &str, is_selected: bool) -> Response {
        let response = self.ui.interact(rect, self.ui.scope_id().with(name), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| WidgetInfo::selected(Kind::Button, true, is_selected, name));
        response
    }

    /// The large button that goes on. The keys Space and Enter do the same.
    fn main_button(&self, center: Pos2, text: &str) -> bool {
        let k = self.k;
        let size = vec2((self.width(text, Type::Slab, 38.0 * k) + 110.0 * k).max(300.0 * k), 82.0 * k);
        let rect = Rect::from_center_size(center, size);
        let response = self.button(rect, text, false);
        let color = if response.hovered() { blend(GREEN, WHITE, 0.16) } else { GREEN };
        self.sign(if response.is_pointer_button_down_on() { rect.translate(vec2(0.0, 2.0 * k)) } else { rect }, color, WHITE);
        self.text(rect.center() - vec2(12.0 * k, 0.0), Side::Center, text, Type::Slab, 38.0 * k, paint(WHITE, 1.0));
        self.pen(pos2(rect.right() - 36.0 * k, rect.center().y), 14.0 * k, paint(WHITE, 1.0)).triangle(1.0);
        response.clicked()
    }

    /// A small dark button. `side` tells which end of the button is at the point.
    fn quiet_button(&self, at: Pos2, side: Side, text: &str) -> (bool, f32) {
        let k = self.k;
        let width = self.width(text, Type::Heavy, 17.0 * k) + 40.0 * k;
        let left = at.x - match side { Side::Left => 0.0, Side::Center => width / 2.0, Side::Right => width };
        let rect = Rect::from_min_size(pos2(left, at.y - 24.0 * k), vec2(width, 48.0 * k));
        let response = self.button(rect, text, false);
        self.fill(rect, 10.0 * k, paint(INK, if response.hovered() { 1.0 } else { 0.82 }));
        if response.hovered() {
            self.frame(rect, 10.0 * k, 2.0 * k, paint(YELLOW, 1.0));
        }
        self.text(rect.center(), Side::Center, text, Type::Heavy, 17.0 * k, paint(WHITE, 1.0));
        (response.clicked(), width)
    }

    // The start screen

    fn players(&mut self, session: &mut Session) {
        let k = self.k;
        self.shade(0.22);
        // A click beside the controls ends the change of a name. The background comes first, so the controls stay in front of it.
        if self.ui.interact(self.area, self.ui.scope_id().with("background"), Sense::click()).clicked() {
            session.finish_naming();
        }
        let origin = self.area.center() - vec2(640.0, 430.0) * k;
        let at = |x: f32, y: f32| origin + vec2(x, y) * k;
        self.title_road(at(640.0, 80.0), crate::NAME);

        for player in 0..CARS {
            let corner = at(28.0 + 412.0 * (player % 3) as f32, 164.0 + 284.0 * (player / 3) as f32);
            self.player_card(session, player, Rect::from_min_size(corner, vec2(400.0, 270.0) * k));
        }

        let notice = session.notice.clone().or_else(|| session.shared_key());
        let text = match (session.capture, &notice) {
            (Some(Capture { player, action }), None) => {
                let key = ["left", "right", "power"][action as usize];
                format!("{}: press the {key} key. Escape cancels.", session.settings.players[player].name)
            }
            (_, Some(notice)) => notice.clone(),
            _ if session.naming.is_some() => format!("Type a name, and then press {}.", if cfg!(target_os = "macos") { "Return" } else { "Enter" }),
            _ => String::new(),
        };
        if !text.is_empty() {
            let width = self.width(&text, Type::Heavy, 18.0 * k) + 48.0 * k;
            let rect = Rect::from_center_size(at(640.0, 730.0 - 1.0), vec2(width, 34.0 * k));
            self.fill(rect, 9.0 * k, paint(YELLOW, 1.0));
            self.text(rect.center(), Side::Center, &text, Type::Heavy, 18.0 * k, paint(INK, 1.0));
        }

        if self.main_button(at(640.0, 797.0), "Race") {
            session.show_biome();
        }
        let y = 797.0;
        let music = if session.settings.music_on { "Music on" } else { "Music off" };
        let (clicked, width) = self.quiet_button(at(28.0, y), Side::Left, music);
        if clicked {
            session.settings.music_on = !session.settings.music_on;
        }
        if self.quiet_button(at(28.0, y) + vec2(width + 12.0 * k, 0.0), Side::Left, if session.settings.sound_on { "Sound on" } else { "Sound off" }).0 {
            session.settings.sound_on = !session.settings.sound_on;
        }
        let (clicked, width) = self.quiet_button(at(1252.0, y), Side::Right, "Quit");
        if clicked {
            self.wish = Some(Wish::Quit);
        }
        if self.quiet_button(at(1252.0, y) - vec2(width + 12.0 * k, 0.0), Side::Right, "Full screen").0 {
            self.wish = Some(Wish::FullScreen);
        }
    }

    /// The sign about a new version of the game. It covers the start screen.
    fn update(&mut self, session: &mut Session, step: Step) {
        let k = self.k;
        // The controls below the sign must not get the clicks.
        self.ui.interact(self.area, self.ui.scope_id().with("cover"), Sense::click_and_drag());
        self.shade(0.5);
        let center = self.area.center();
        self.sign(Rect::from_center_size(center, vec2(680.0, 340.0) * k), YELLOW, INK);
        let title = |text: &str| {
            self.text(center - vec2(0.0, 104.0) * k, Side::Center, text, Type::Slab, self.fitted(text, Type::Slab, 46.0 * k, 600.0 * k), paint(INK, 1.0));
        };
        let line = |text: &str| self.paragraph(center - vec2(0.0, 62.0) * k, text, 19.0 * k, 580.0 * k, paint(INK, 1.0), true);
        match step {
            Step::None => {}
            Step::Ready(release) => {
                title(&format!("{} {} is here", crate::NAME, release.version));
                let can_install = session.updates.can_install();
                line(&if can_install {
                    format!("You have version {}. The update keeps your progress.", env!("CARGO_PKG_VERSION"))
                } else {
                    format!("You have version {}. Get the new one from our page.", env!("CARGO_PKG_VERSION"))
                });
                if self.main_button(center + vec2(0.0, 34.0) * k, if can_install { "Update" } else { "Open the page" }) {
                    if can_install { session.updates.install() } else { session.updates.open_page() }
                }
                // The two small buttons together are in the center.
                let half = |text| self.width(text, Type::Heavy, 17.0 * k) / 2.0;
                let middle = center + vec2(half("Skip this version") - half("Later"), 122.0 * k);
                if self.quiet_button(middle - vec2(6.0 * k, 0.0), Side::Right, "Skip this version").0 {
                    session.skip_update();
                }
                if self.quiet_button(middle + vec2(6.0 * k, 0.0), Side::Left, "Later").0 {
                    session.updates.close();
                }
            }
            Step::Loading(part) => {
                title("The new version is on its way");
                line("The game starts again when it is ready.");
                let bar = Rect::from_center_size(center + vec2(0.0, 24.0) * k, vec2(520.0, 34.0) * k);
                self.fill(bar, 17.0 * k, paint(INK, 0.18));
                let width = (bar.width() * part).max(bar.height());
                self.fill(Rect::from_min_size(bar.min, vec2(width, bar.height())), 17.0 * k, paint(GREEN, 1.0));
                self.frame(bar, 17.0 * k, 3.0 * k, paint(INK, 1.0));
                if self.quiet_button(center + vec2(0.0, 122.0) * k, Side::Center, "Stop").0 {
                    session.updates.close();
                }
            }
            Step::Installed => {
                title("The new version is ready");
                line("The game starts again now.");
            }
            Step::Failed(problem) => {
                title("The update did not work");
                line(&problem);
                if self.main_button(center + vec2(0.0, 34.0) * k, "Open the page") {
                    session.updates.open_page();
                }
                if self.quiet_button(center + vec2(0.0, 122.0) * k, Side::Center, "Later").0 {
                    session.updates.close();
                }
            }
        }
    }

    /// The title stands on a road that goes from the left to the right side of the window.
    fn title_road(&self, center: Pos2, title: &str) {
        let k = self.k;
        let band = Rect::from_x_y_ranges(self.area.x_range(), center.y - 50.0 * k..=center.y + 50.0 * k);
        self.fill(band, 0.0, paint(INK, 0.94));
        for y in [band.top() + 8.0 * k, band.bottom() - 8.0 * k] {
            self.fill(Rect::from_x_y_ranges(self.area.x_range(), y - 2.0 * k..=y + 2.0 * k), 0.0, paint(WHITE, 0.9));
        }
        let half = self.width(title, Type::Slab, 70.0 * k) / 2.0 + 34.0 * k;
        for side in [-1.0, 1.0] {
            let mut x = half;
            while x < self.area.width() / 2.0 {
                let dash = Rect::from_center_size(center + vec2((x + 26.0 * k) * side, 0.0), vec2(52.0, 7.0) * k);
                self.fill(dash, 0.0, paint(YELLOW, 1.0));
                x += 88.0 * k;
            }
        }
        self.text(center - vec2(0.0, 4.0 * k), Side::Center, title, Type::Slab, 70.0 * k, paint(WHITE, 1.0));
    }

    /// The account of a player looks like a license plate.
    fn player_card(&mut self, session: &mut Session, player: usize, rect: Rect) {
        let k = self.k;
        let (role, ride) = (session.settings.players[player].role, session.settings.players[player].ride);
        let is_off = role == Role::Off;
        let color = ride.rgb();
        let old = self.ui.opacity();
        self.sign(rect, WHITE, color);
        if is_off {
            self.ui.set_opacity(old * 0.38);
        }
        let at = |x: f32, y: f32| rect.min + vec2(x, y) * k;

        // The car. The middle of the cell contains the complete car.
        let cell = [(player % 3) as f32 / 3.0, (player / 3) as f32 / 2.0];
        let part = Rect::from_min_max(pos2(cell[0], cell[1] + 0.068), pos2(cell[0] + 1.0 / 3.0, cell[1] + 0.3795));
        self.ui.painter().image(self.room, Rect::from_min_size(at(10.0, 52.0), vec2(260.0, 162.0) * k), part, Color32::WHITE);

        // The power
        let center = at(326.0, 122.0);
        self.ui.painter().circle_filled(center, 31.0 * k, paint(INK, 1.0));
        self.pen(center, 19.0 * k, paint(YELLOW, 1.0)).power(ride.power);
        self.text(at(326.0, 172.0), Side::Center, ride.power.title(), Type::Heavy, 16.0 * k, paint(INK, 1.0));

        self.ui.set_opacity(old);
        self.name_tag(session, player, Rect::from_min_size(at(22.0, 18.0), vec2(290.0, 42.0) * k));

        // The setting circle opens the garage.
        let gear = Rect::from_center_size(at(360.0, 40.0), Vec2::splat(48.0 * k));
        let response = self.button(gear, &format!("Edit the car of player {}", player + 1), false).on_hover_text("Edit the car");
        let circle = if response.hovered() { blend(color, INK, 0.25) } else { color };
        self.ui.painter().circle_filled(gear.center(), 23.0 * k, paint(circle, 1.0));
        self.pen(gear.center(), 14.0 * k, paint(letters(circle), 1.0)).gear(paint(circle, 1.0));
        if response.clicked() {
            session.open_garage(player);
        }

        // Off, race, or bot
        let mut x = 18.0;
        self.fill(Rect::from_min_size(at(x, 215.0), vec2(180.0, 38.0) * k), 9.0 * k, paint(INK, 0.1));
        for option in Role::ALL {
            let chip = Rect::from_min_size(at(x + 2.0, 217.0), vec2(57.0, 34.0) * k);
            let is_on = option == role;
            let response = self.button(chip, &format!("Player {}: {}", player + 1, option.title()), is_on);
            if is_on || response.hovered() {
                let color = if !is_on { paint(INK, 0.12) } else if option == Role::Person { paint(GREEN, 1.0) } else { paint(INK, 1.0) };
                self.fill(chip, 7.0 * k, color);
            }
            self.text(chip.center(), Side::Center, option.title(), Type::Heavy, 16.0 * k, if is_on { paint(WHITE, 1.0) } else { paint(INK, 0.8) });
            if response.clicked() {
                session.set_role(option, player);
            }
            x += 59.0;
        }

        if role == Role::Person {
            for (i, action) in Action::ALL.into_iter().enumerate() {
                self.key_cap(session, player, action, Rect::from_min_size(at(212.0 + 58.0 * i as f32, 206.0), vec2(54.0, 48.0) * k));
            }
        }
    }

    fn key_cap(&mut self, session: &mut Session, player: usize, action: Action, rect: Rect) {
        let k = self.k;
        let waits = session.capture == Some(Capture { player, action });
        let key = session.settings.players[player].key(action).clone();
        let job = ["left", "right", "power"][action as usize];
        let response = self.button(rect, &format!("Player {}, {job} key: {}", player + 1, key.label), false).on_hover_text(format!("Change the {job} key"));
        let back = if waits { YELLOW } else if response.hovered() { blend(INK, WHITE, 0.2) } else { INK };
        self.fill(rect, 8.0 * k, paint(back, 1.0));
        let front = paint(letters(back), 1.0);
        // A small sign shows what the key does.
        let sign = self.pen(pos2(rect.center().x, rect.top() + 11.0 * k), 5.5 * k, paint(if waits { INK } else { YELLOW }, 1.0));
        match action {
            Action::Left => sign.triangle(-1.0),
            Action::Right => sign.triangle(1.0),
            Action::Power => sign.power(Power::Lightning),
        }
        let center = pos2(rect.center().x, rect.top() + 31.0 * k);
        if waits {
            self.text(center, Side::Center, "?", Type::Heavy, 19.0 * k, front);
        } else {
            self.key_label(center, &key.label, key.code, 17.0 * k, 46.0 * k, front);
        }
        if response.clicked() {
            session.begin_capture(player, action);
        }
    }

    /// Draws the name of a key. The arrow keys get an arrow.
    fn key_label(&self, center: Pos2, label: &str, code: KeyCode, size: f32, width: f32, color: Color32) {
        let way = match code {
            KeyCode::ArrowLeft => vec2(-1.0, 0.0),
            KeyCode::ArrowRight => vec2(1.0, 0.0),
            KeyCode::ArrowUp => vec2(0.0, -1.0),
            KeyCode::ArrowDown => vec2(0.0, 1.0),
            _ => {
                self.text(center, Side::Center, label, Type::Heavy, self.fitted(label, Type::Heavy, size, width), color);
                return;
            }
        };
        self.pen(center, size * 0.5, color).arrow(way);
    }

    /// The name of a player. A click changes it into a text field.
    fn name_tag(&mut self, session: &mut Session, player: usize, rect: Rect) {
        let k = self.k;
        let ink = paint(INK, if session.settings.players[player].role == Role::Off { 0.6 } else { 1.0 });
        if session.naming == Some(player) {
            self.fill(rect, 8.0 * k, paint(YELLOW, 0.35));
            self.name_field(session, player, rect.shrink2(vec2(8.0 * k, 0.0)));
            return;
        }
        let name = &session.settings.players[player].name;
        let response = self.button(rect, &format!("Player {}, name: {name}", player + 1), false).on_hover_text("Change the name");
        if response.hovered() {
            self.fill(rect, 8.0 * k, paint(INK, 0.08));
        }
        let size = self.fitted(name, Type::Slab, 33.0 * k, rect.width() - 16.0 * k);
        self.text(pos2(rect.left() + 8.0 * k, rect.center().y), Side::Left, name, Type::Slab, size, ink);
        if response.clicked() {
            session.begin_naming(player);
        }
    }

    fn name_field(&mut self, session: &mut Session, player: usize, rect: Rect) {
        let id = Id::unique(("name", player));
        let size = self.fitted(&session.draft, Type::Slab, 33.0 * self.k, rect.width() - 6.0 * self.k);
        let sample = self.layout("H", Type::Slab, size);
        let top = rect.center().y - Self::capital_center(&sample, Type::Slab, size);
        let place = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), sample.size().y));
        let field = TextEdit::singleline(&mut session.draft).id(id).font(Type::Slab.font(size)).text_color(paint(INK, 1.0)).char_limit(Player::NAME_LIMIT);
        let field = field.frame(Frame::NONE).margin(Margin::ZERO).desired_width(place.width()).align(Align2::LEFT_TOP);
        let is_new = TextEditState::load(self.ui.ctx(), id).is_none();
        let response = self.ui.put(place, field);
        if is_new {
            // The complete name is selected at the start, so the first letter replaces it.
            response.request_focus();
            let mut state = TextEditState::load(self.ui.ctx(), id).unwrap_or_default();
            state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(session.draft.chars().count()))));
            state.store(self.ui.ctx(), id);
        } else if response.lost_focus() {
            session.finish_naming();
        }
    }

    // The garage

    fn garage(&mut self, session: &mut Session, player: usize) {
        let k = self.k;
        self.shade(0.45);
        let origin = self.area.center() - vec2(640.0, 430.0) * k;
        let at = |x: f32, y: f32| origin + vec2(x, y) * k;
        let ride = session.settings.players[player].ride;
        let name = session.settings.players[player].name.clone();

        // The car turns on a plate.
        let left = Rect::from_min_max(at(28.0, 36.0), at(660.0, 744.0));
        self.sign(left, WHITE, ride.rgb());
        let title = format!("{name}'s car");
        self.text(at(62.0, 86.0), Side::Left, &title, Type::Slab, self.fitted(&title, Type::Slab, 42.0 * k, 560.0 * k), paint(INK, 1.0));
        self.ui.painter().image(self.room, Rect::from_min_size(at(38.0, 126.0), vec2(612.0, 408.0) * k), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        for (i, (label, value)) in ["Speed", "Start", "Turns", "Grass"].into_iter().zip(ride.kind.stats()).enumerate() {
            let y = 566.0 + 38.0 * i as f32;
            self.text(at(66.0, y), Side::Left, label, Type::Heavy, 19.0 * k, paint(INK, 1.0));
            let bar = Rect::from_min_size(at(156.0, y - 8.0), vec2(300.0, 16.0) * k);
            self.fill(bar, 8.0 * k, paint(INK, 0.12));
            self.fill(Rect::from_min_size(bar.min, vec2(bar.width() * value, bar.height())), 8.0 * k, paint(ride.rgb(), 1.0));
            self.frame(bar, 8.0 * k, 1.5 * k, paint(INK, 0.35));
        }
        let center = at(556.0, 604.0);
        self.ui.painter().circle_filled(center, 42.0 * k, paint(INK, 1.0));
        self.pen(center, 26.0 * k, paint(YELLOW, 1.0)).power(ride.power);
        self.text(at(556.0, 672.0), Side::Center, ride.power.title(), Type::Heavy, 18.0 * k, paint(INK, 1.0));

        // The choices
        let right = Rect::from_min_max(at(680.0, 36.0), at(1252.0, 744.0));
        self.sign(right, WHITE, INK);
        for (i, (tab, title)) in [(Tab::Car, "Car"), (Tab::Paint, "Paint"), (Tab::Power, "Power")].into_iter().enumerate() {
            let rect = Rect::from_min_size(at(702.0 + 178.0 * i as f32, 58.0), vec2(170.0, 54.0) * k);
            let is_on = session.tab == tab;
            let response = self.button(rect, title, is_on);
            self.fill(rect, 10.0 * k, if is_on { paint(INK, 1.0) } else { paint(INK, if response.hovered() { 0.18 } else { 0.08 }) });
            self.text(rect.center(), Side::Center, title, Type::Slab, 27.0 * k, if is_on { paint(WHITE, 1.0) } else { paint(INK, 1.0) });
            if response.clicked() {
                session.tab = tab;
            }
        }
        let corner = at(702.0, 134.0);
        let new = match session.tab {
            Tab::Car => self.car_tab(ride, corner),
            Tab::Paint => self.paint_tab(ride, corner),
            Tab::Power => self.power_tab(ride, corner),
        };
        if let Some(new) = new {
            session.change_ride(player, |ride| *ride = new);
        }
        if self.main_button(at(640.0, 797.0), "Done") {
            session.show_players();
        }
        for (x, side, step, label) in [(28.0, Side::Left, CARS - 1, "Previous player"), (1252.0, Side::Right, 1, "Next player")] {
            if self.quiet_button(at(x, 797.0), side, label).0 {
                session.open_garage((player + step) % CARS);
            }
        }
    }

    fn heading(&self, at: Pos2, text: &str) {
        self.text(at, Side::Left, text, Type::Slab, 23.0 * self.k, paint(INK, 1.0));
    }

    /// One option in the garage. Returns the response, and draws a yellow plate for the selected option.
    fn option(&self, rect: Rect, name: &str, is_on: bool) -> Response {
        let k = self.k;
        let response = self.button(rect, name, is_on);
        let back = if is_on { paint(YELLOW, 1.0) } else { paint(INK, if response.hovered() { 0.16 } else { 0.07 }) };
        self.fill(rect, 10.0 * k, back);
        if is_on {
            self.frame(rect, 10.0 * k, 2.5 * k, paint(INK, 1.0));
        }
        response
    }

    fn car_tab(&self, ride: Ride, corner: Pos2) -> Option<Ride> {
        let k = self.k;
        let mut new = None;
        self.heading(corner + vec2(0.0, 12.0 * k), "Type of car");
        for (i, kind) in CarKind::ALL.into_iter().enumerate() {
            let rect = Rect::from_min_size(corner + vec2(266.0 * (i % 2) as f32, 34.0 + 104.0 * (i / 2) as f32) * k, vec2(260.0, 96.0) * k);
            if self.option(rect, kind.title(), kind == ride.kind).clicked() {
                new = Some(Ride { kind, ..ride });
            }
            self.text(rect.min + vec2(16.0, 25.0) * k, Side::Left, kind.title(), Type::Slab, 23.0 * k, paint(INK, 1.0));
            self.paragraph(rect.min + vec2(16.0, 41.0) * k, kind.detail(), 15.0 * k, 232.0 * k, paint(INK, 0.85), false);
        }
        self.heading(corner + vec2(0.0, 380.0) * k, "On the roof");
        for (i, topper) in Topper::ALL.into_iter().enumerate() {
            let rect = Rect::from_min_size(corner + vec2(132.5 * (i % 4) as f32, 402.0 + 78.0 * (i / 4) as f32) * k, vec2(127.0, 70.0) * k);
            if self.option(rect, topper.title(), topper == ride.topper).clicked() {
                new = Some(Ride { topper, ..ride });
            }
            self.text(rect.center(), Side::Center, topper.title(), Type::Heavy, 18.0 * k, paint(INK, 1.0));
        }
        new
    }

    fn swatches(&self, corner: Pos2, selected: usize, title: &str) -> Option<usize> {
        let k = self.k;
        let mut clicked = None;
        for (i, (name, rgb)) in COLORS.into_iter().enumerate() {
            let center = corner + vec2(36.0 + 75.5 * (i % 7) as f32, 32.0 + 68.0 * (i / 7) as f32) * k;
            let rect = Rect::from_center_size(center, Vec2::splat(62.0 * k));
            let response = self.button(rect, &format!("{title}: {name}"), i == selected).on_hover_text(name);
            if i == selected {
                self.ui.painter().circle_filled(center, 31.0 * k, paint(INK, 1.0));
                self.ui.painter().circle_filled(center, 27.0 * k, paint(WHITE, 1.0));
            }
            self.ui.painter().circle_filled(center, if response.hovered() { 25.0 } else { 23.0 } * k, paint(rgb, 1.0));
            self.ui.painter().circle_stroke(center, 23.0 * k, Stroke::new(1.5 * k, paint(INK, 0.3)));
            if response.clicked() {
                clicked = Some(i);
            }
        }
        clicked
    }

    fn paint_tab(&self, ride: Ride, corner: Pos2) -> Option<Ride> {
        let k = self.k;
        let mut new = None;
        self.heading(corner + vec2(0.0, 12.0) * k, "Color");
        if let Some(color) = self.swatches(corner + vec2(0.0, 28.0) * k, ride.color, "Color") {
            new = Some(Ride { color, ..ride });
        }
        self.heading(corner + vec2(0.0, 194.0) * k, "Pattern");
        for (i, pattern) in Pattern::ALL.into_iter().enumerate() {
            let rect = Rect::from_min_size(corner + vec2(132.5 * (i % 4) as f32, 214.0 + 66.0 * (i / 4) as f32) * k, vec2(127.0, 58.0) * k);
            if self.option(rect, pattern.title(), pattern == ride.pattern).clicked() {
                new = Some(Ride { pattern, ..ride });
            }
            self.text(rect.center(), Side::Center, pattern.title(), Type::Heavy, 18.0 * k, paint(INK, 1.0));
        }
        self.heading(corner + vec2(0.0, 372.0) * k, "Color of the pattern");
        if let Some(accent) = self.swatches(corner + vec2(0.0, 388.0) * k, ride.accent, "Color of the pattern") {
            new = Some(Ride { accent, ..ride });
        }
        new
    }

    fn power_tab(&self, ride: Ride, corner: Pos2) -> Option<Ride> {
        let k = self.k;
        let mut new = None;
        self.heading(corner + vec2(0.0, 12.0) * k, "Special power");
        for (i, power) in Power::ALL.into_iter().enumerate() {
            let rect = Rect::from_min_size(corner + vec2(266.0 * (i % 2) as f32, 34.0 + 136.0 * (i / 2) as f32) * k, vec2(260.0, 128.0) * k);
            if self.option(rect, power.title(), power == ride.power).clicked() {
                new = Some(Ride { power, ..ride });
            }
            let center = rect.min + vec2(36.0, 34.0) * k;
            self.ui.painter().circle_filled(center, 23.0 * k, paint(INK, 1.0));
            self.pen(center, 14.0 * k, paint(YELLOW, 1.0)).power(power);
            self.text(rect.min + vec2(70.0, 34.0) * k, Side::Left, power.title(), Type::Slab, 23.0 * k, paint(INK, 1.0));
            self.paragraph(rect.min + vec2(16.0, 63.0) * k, power.detail(), 15.0 * k, 232.0 * k, paint(INK, 0.85), false);
        }
        new
    }

    // The biome

    fn biome(&mut self, session: &mut Session) {
        let k = self.k;
        self.shade(0.12);
        let origin = self.area.center() - vec2(640.0, 430.0) * k;
        let at = |x: f32, y: f32| origin + vec2(x, y) * k;
        let (id, biome) = (session.id, session.id.biome());
        let last_open = session.settings.progress.last_open();
        let color = palette(biome).sign;

        // The large sign of the biome
        let sign = Rect::from_min_max(at(230.0, 34.0), at(1050.0, 254.0));
        self.sign(sign, color, WHITE);
        self.text(at(640.0, 74.0), Side::Center, &format!("Biome {} of 10", id.biome + 1), Type::Heavy, 22.0 * k, paint(YELLOW, 1.0));
        self.text(at(640.0, 128.0), Side::Center, biome.title(), Type::Slab, 66.0 * k, paint(WHITE, 1.0));
        self.text(at(640.0, 184.0), Side::Center, biome.detail(), Type::Body, self.fitted(biome.detail(), Type::Body, 19.0 * k, 760.0 * k), paint(WHITE, 1.0));
        // One dot for each biome
        for (i, biome) in session.settings.progress.biomes.iter().enumerate() {
            let center = at(640.0 + (i as f32 - 4.5) * 34.0, 222.0);
            self.ui.painter().circle_filled(center, 9.0 * k, if biome.is_done { paint(YELLOW, 1.0) } else { paint(BLACK, 0.28) });
            if i == id.biome {
                self.ui.painter().circle_stroke(center, 12.5 * k, Stroke::new(2.5 * k, paint(WHITE, 1.0)));
            }
        }
        for (x, way, is_open) in [(176.0, -1.0, id.biome > 0), (1104.0, 1.0, id.biome < last_open)] {
            if !is_open {
                continue;
            }
            let rect = Rect::from_center_size(at(x, 144.0), Vec2::splat(72.0 * k));
            let response = self.button(rect, if way < 0.0 { "Biome before" } else { "Next biome" }, false);
            self.ui.painter().circle_filled(rect.center(), 34.0 * k, paint(INK, if response.hovered() { 1.0 } else { 0.82 }));
            self.pen(rect.center(), 18.0 * k, paint(WHITE, 1.0)).triangle(way);
            if response.clicked() {
                session.select_biome((id.biome as f32 + way) as usize);
            }
        }

        // The five races
        for race in 0..5 {
            let this = RaceId::new(id.biome, race);
            let rect = Rect::from_min_size(at(40.0 + 242.0 * race as f32, 474.0), vec2(232.0, 158.0) * k);
            self.race_card(session, this, rect);
        }

        self.wins(session, Rect::from_min_max(at(40.0, 646.0), at(1240.0, 724.0)));
        if self.main_button(at(640.0, 797.0), "Start") {
            session.start_race();
        }
        if self.quiet_button(at(40.0, 797.0), Side::Left, "Change players").0 {
            session.show_players();
        }
        let label = if session.asks_reset { "Delete all progress?" } else { "Start over" };
        if self.quiet_button(at(1240.0, 797.0), Side::Right, label).0 {
            session.reset_progress();
        }
    }

    fn race_card(&mut self, session: &mut Session, id: RaceId, rect: Rect) {
        let k = self.k;
        let progress = &session.settings.progress;
        let (is_open, is_on) = (progress.is_open(id), session.id == id);
        let passed = progress.biomes[id.biome].passed[id.race];
        let record = progress.biomes[id.biome].records[id.race].clone();
        let at = |x: f32, y: f32| rect.min + vec2(x, y) * k;
        let response = self.button(rect, &format!("Race {}: {}", id.race + 1, id.title()), is_on);
        let rect = if is_on { rect.translate(vec2(0.0, -8.0 * k)) } else { rect };
        let at = |x: f32, y: f32| at(x, y) + (rect.min - at(0.0, 0.0));
        self.sign(rect, if is_on { YELLOW } else if is_open { WHITE } else { hex(0xB9BCC2) }, INK);
        let ink = paint(INK, if is_open { 1.0 } else { 0.7 });
        self.text(at(22.0, 34.0), Side::Left, &format!("Race {}", id.race + 1), Type::Heavy, 17.0 * k, ink);
        self.text(at(22.0, 66.0), Side::Left, id.title(), Type::Slab, self.fitted(id.title(), Type::Slab, 26.0 * k, 190.0 * k), ink);
        self.text(at(22.0, 102.0), Side::Left, &format!("Beat {}", clock(id.target())), Type::Heavy, 20.0 * k, ink);
        let best = match &record {
            Some(record) => format!("Best {} by {}", clock(record.time), record.name),
            None if is_open => "No time yet".into(),
            None => format!("Pass race {} first", id.race),
        };
        self.text(at(22.0, 130.0), Side::Left, &best, Type::Body, self.fitted(&best, Type::Body, 15.5 * k, 190.0 * k), ink);
        let corner = at(200.0, 34.0);
        if passed {
            self.ui.painter().circle_filled(corner, 15.0 * k, paint(GREEN, 1.0));
            self.pen(corner, 8.5 * k, paint(WHITE, 1.0)).check();
        } else if !is_open {
            self.pen(corner, 12.0 * k, paint(INK, 0.6)).lock();
        }
        if response.clicked() {
            session.select(id);
        }
    }

    /// Shows who has a win in this biome, and the two ways to the next biome.
    fn wins(&self, session: &Session, rect: Rect) {
        let k = self.k;
        self.fill(rect, 14.0 * k, paint(INK, 0.9));
        let biome = &session.settings.progress.biomes[session.id.biome];
        let persons: Vec<usize> = session.racers().into_iter().filter(|i| session.settings.players[*i].role == Role::Person).collect();
        let passed = biome.passed.iter().filter(|p| **p).count();
        let text = if biome.is_done {
            "This biome is complete. You can race here again at any time.".into()
        } else if persons.len() > 1 {
            format!("To open the next biome, beat the time in all 5 races ({passed} of 5 done), or let each racer win one race.")
        } else {
            format!("To open the next biome, beat the time in all 5 races ({passed} of 5 done).")
        };
        let has_cups = persons.len() > 1;
        let y = |part: f32| rect.top() + rect.height() * part;
        self.text(pos2(rect.center().x, y(if has_cups { 0.3 } else { 0.5 })), Side::Center, &text, Type::Heavy, 18.0 * k, paint(WHITE, 1.0));
        if !has_cups {
            return;
        }
        let size = 17.0 * k;
        let widths: Vec<f32> = persons.iter().map(|i| self.width(&session.settings.players[*i].name, Type::Heavy, size) + 58.0 * k).collect();
        let mut x = rect.center().x - widths.iter().sum::<f32>() / 2.0 + 12.0 * k;
        for (player, width) in persons.iter().zip(widths) {
            let has_win = biome.winners.contains(player);
            let color = if has_win { paint(YELLOW, 1.0) } else { paint(WHITE, 0.3) };
            self.pen(pos2(x + 10.0 * k, y(0.7)), 11.0 * k, color).cup();
            self.text(pos2(x + 28.0 * k, y(0.7)), Side::Left, &session.settings.players[*player].name, Type::Heavy, size, if has_win { paint(YELLOW, 1.0) } else { paint(WHITE, 0.75) });
            x += width;
        }
    }

    // The race

    fn race(&mut self, session: &Session) {
        let (views, spare) = split(session.cameras.len());
        let full = |[x, y, w, h]: [f32; 4]| Rect::from_min_size(spot(self.area, x, y), vec2(self.area.width() * w, self.area.height() * h));
        for (view, (car, chase)) in views.iter().zip(&session.cameras) {
            let rect = full(*view);
            let old = self.ui.clip_rect();
            self.ui.set_clip_rect(rect);
            self.name_signs(session, *car, &chase.camera, rect);
            self.view_signs(session, *car, rect, view[0] > 0.0);
            self.ui.set_clip_rect(old);
        }
        match spare {
            Some(part) => self.board(session, full(part)),
            None => {
                let size = (self.area.height() * if session.cameras.len() > 4 { 0.15 } else { 0.19 }).clamp(90.0, 210.0);
                let at = match session.cameras.len() {
                    1 => self.area.right_bottom() - vec2(size * 0.62, size * 0.62),
                    2 => pos2(self.area.center().x, self.area.bottom() - size * 0.62),
                    3 | 4 => self.area.center(),
                    // The map is between the views, where no car is.
                    _ => spot(self.area, 1.0 / 3.0, 0.5),
                };
                let rect = Rect::from_center_size(at, Vec2::splat(size));
                self.ui.painter().circle_filled(rect.center(), size * 0.58, paint(INK, 0.72));
                self.map(session, rect.shrink(size * 0.1));
            }
        }
        self.race_clock(session);
    }

    /// The time of the race and the time to beat.
    fn race_clock(&self, session: &Session) {
        let k = self.k * if session.cameras.len() > 1 { 0.8 } else { 1.0 };
        let (time, target) = (clock(session.race.time), format!("Beat {}", clock(session.id.target())));
        let rect = Rect::from_min_size(pos2(self.area.center().x - 95.0 * k, self.area.top() + 10.0 * k), vec2(190.0, 74.0) * k);
        self.fill(rect, 12.0 * k, paint(INK, 0.88));
        let color = session.time_color();
        self.text(pos2(rect.center().x, rect.top() + 27.0 * k), Side::Center, &time, Type::Heavy, 31.0 * k, paint(if color == RED { hex(0xFF7A70) } else { color }, 1.0));
        self.text(pos2(rect.center().x, rect.top() + 56.0 * k), Side::Center, &target, Type::Heavy, 16.0 * k, paint(YELLOW, 1.0));
    }

    /// The names above the cars. The game draws the far names first, so the near names are in front.
    fn name_signs(&self, session: &Session, own: usize, camera: &crate::camera::Camera, view: Rect) {
        let aspect = view.width() / view.height();
        let mut tags: Vec<(f32, Pos2, usize)> = session
            .race
            .cars
            .iter()
            .enumerate()
            .filter_map(|(i, car)| {
                let (x, y, distance) = camera.project(aspect, place(car) + Vec3::Y * 2.25)?;
                ((-0.1..1.1).contains(&x) && distance < 130.0).then(|| (distance, spot(view, x, y), i))
            })
            .collect();
        tags.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (distance, at, car) in tags {
            let player = session.player(car);
            let size = (view.height() * 0.42 / distance).clamp(9.0, 17.0) * (self.k * 0.5 + 0.5) * if car == own { 0.92 } else { 1.0 };
            // A far car and a car behind the player have thin signs.
            let opacity = (1.0 - speeders_rules::smoothstep(80.0, 130.0, distance)) * speeders_rules::smoothstep(3.0, 5.5, distance);
            let color = player.ride.rgb();
            let width = self.width(&player.name, Type::Heavy, size) + size * 1.1;
            let rect = Rect::from_center_size(at - vec2(0.0, size * 0.9), vec2(width, size * 1.65));
            let tip = vec![rect.center_bottom() + vec2(-size * 0.35, -0.5), rect.center_bottom() + vec2(size * 0.35, -0.5), rect.center_bottom() + vec2(0.0, size * 0.42)];
            self.ui.painter().add(Shape::convex_polygon(tip, paint(color, opacity), Stroke::NONE));
            self.fill(rect, size * 0.45, paint(color, opacity));
            self.frame(rect, size * 0.45, (size * 0.1).max(1.0), paint(BLACK, 0.3 * opacity));
            self.text(rect.center(), Side::Center, &player.name, Type::Heavy, size, paint(letters(color), opacity));
        }
    }

    /// The place, the lap, the power, and the messages of one player.
    /// The signs of a view on the right are at its right side, because the clock and the map are in the middle.
    fn view_signs(&self, session: &Session, car: usize, view: Rect, is_right: bool) {
        let state = &session.race.cars[car];
        let player = session.player(car);
        let h = (view.width() / 620.0).min(view.height() / 430.0).clamp(0.5, 1.5);
        let race = &session.race;

        // The place and the lap
        let (side, way) = if is_right { (Side::Right, -1.0) } else { (Side::Left, 1.0) };
        let edge = |x: f32, y: f32| pos2(if is_right { view.right() } else { view.left() } + x * way * h, y);
        self.bold_text(edge(20.0, view.top() + 38.0 * h), side, ordinal(state.place), Type::Slab, 46.0 * h, if state.place == 1 { YELLOW } else { WHITE }, 1.0);
        let lap = (state.lap(race.track.length) + 1).min(race.course.laps);
        self.bold_text(edge(20.0, view.top() + 76.0 * h), side, &format!("Lap {lap} of {}", race.course.laps), Type::Heavy, 18.0 * h, WHITE, 1.0);

        // The power with its key. The ring shows how much of the power is ready.
        let center = edge(56.0, view.bottom() - 52.0 * h);
        let is_ready = state.charge >= 1.0 && state.finish.is_none();
        let painter = self.ui.painter();
        let grow = if is_ready { 1.0 + 0.05 * (session.time * 7.0).sin() } else { 1.0 };
        painter.circle_filled(center, 36.0 * h * grow, paint(if is_ready { YELLOW } else { INK }, 0.92));
        if !is_ready {
            let arc: Vec<Pos2> = (0..=40).map(|i| i as f32 / 40.0 * state.charge * TAU - TAU / 4.0).map(|a| center + Vec2::angled(a) * 32.0 * h).collect();
            painter.add(Shape::line(arc, Stroke::new(5.0 * h, paint(YELLOW, 1.0))));
        }
        self.pen(center, 19.0 * h * grow, paint(if is_ready { INK } else { blend(INK, WHITE, 0.6) }, 1.0)).power(state.power);
        if is_ready {
            let key = player.key(Action::Power);
            let cap = Rect::from_center_size(center + vec2(62.0 * way, 0.0) * h, vec2(44.0, 38.0) * h);
            self.fill(cap, 8.0 * h, paint(WHITE, 0.95));
            self.key_label(cap.center(), &key.label, key.code, 19.0 * h, 36.0 * h, paint(INK, 1.0));
        }

        let middle = spot(view, 0.5, 0.32);
        if race.phase == RacePhase::Lights || (session.lights == 4 && race.time < 1.0) {
            // The signs are in the sky, so the road and the cars stay visible.
            let sky = pos2(view.center().x, view.top() + view.height() * 0.13 + 32.0 * h);
            self.start_lights(session.lights, sky, h);
            // The three keys help each player to find the correct place on the keyboard.
            if race.phase == RacePhase::Lights {
                for (i, action) in Action::ALL.into_iter().enumerate() {
                    let cap = Rect::from_center_size(sky + vec2((i as f32 - 1.0) * 92.0, 82.0) * h, vec2(80.0, 66.0) * h);
                    self.fill(cap, 10.0 * h, paint(WHITE, 0.95));
                    let sign = self.pen(cap.center_top() + vec2(0.0, 17.0 * h), 8.0 * h, paint(INK, 0.7));
                    match action {
                        Action::Left => sign.triangle(-1.0),
                        Action::Right => sign.triangle(1.0),
                        Action::Power => sign.power(state.power),
                    }
                    let key = player.key(action);
                    self.key_label(cap.center() + vec2(0.0, 11.0 * h), &key.label, key.code, 26.0 * h, 68.0 * h, paint(INK, 1.0));
                }
            }
        } else if let Some(time) = state.finish {
            self.bold_text(middle, Side::Center, ordinal(state.place), Type::Slab, 88.0 * h, YELLOW, 1.0);
            self.bold_text(middle + vec2(0.0, 66.0 * h), Side::Center, &clock(time), Type::Heavy, 32.0 * h, WHITE, 1.0);
        } else if let Some(left) = race.last_call().filter(|_| race.phase == RacePhase::Racing) {
            self.bold_text(spot(view, 0.5, 0.24), Side::Center, &format!("{} seconds left", left.ceil().max(0.0)), Type::Heavy, 24.0 * h, WHITE, 1.0);
        }
        if let Some(message) = session.messages[car].as_ref().filter(|_| state.finish.is_none()) {
            let (start, end) = ((message.age * 7.0).min(1.0), ((Message::LIFE - message.age) * 3.0).clamp(0.0, 1.0));
            let size = 44.0 * h * (1.35 - 0.35 * start);
            self.bold_text(middle, Side::Center, &message.text, Type::Slab, self.fitted(&message.text, Type::Slab, size, view.width() * 0.9), message.color, end);
        }
    }

    fn start_lights(&self, lights: usize, center: Pos2, h: f32) {
        let rect = Rect::from_center_size(center, vec2(214.0, 76.0) * h);
        self.fill(rect, 16.0 * h, paint(INK, 0.94));
        for i in 0..3 {
            let at = center + vec2((i as f32 - 1.0) * 66.0 * h, 0.0);
            let color = if lights == 4 { paint(hex(0x3BE07A), 1.0) } else if lights > i { paint(hex(0xFF4A40), 1.0) } else { paint(WHITE, 0.14) };
            self.ui.painter().circle_filled(at, 26.0 * h, color);
        }
    }

    /// The track with a dot for each car.
    fn map(&self, session: &Session, rect: Rect) {
        let track = &session.race.track;
        let (low, high) = track.bounds();
        let (center, size) = ((low + high) / 2.0, (high - low).max_element());
        let scale = rect.width() / size;
        let at = |p: speeders_rules::Vec2| rect.center() + vec2(p.x - center.x, p.y - center.y) * scale;
        let points: Vec<Pos2> = track.samples.iter().step_by(4).map(|s| at(s.position)).collect();
        let width = (track.half_width * 2.0 * scale).max(4.0);
        self.ui.painter().add(Shape::closed_line(points, Stroke::new(width, paint(WHITE, 0.85))));
        let start = &track.samples[0];
        let side = start.direction.perp() * track.half_width * 1.6;
        self.ui.painter().line_segment([at(start.position - side), at(start.position + side)], Stroke::new(width * 0.5, paint(RED, 1.0)));
        for car in session.race.order().into_iter().rev() {
            let (state, radius) = (&session.race.cars[car], (rect.width() * 0.035).max(4.0));
            self.ui.painter().circle_filled(at(state.position), radius * 1.45, paint(INK, 1.0));
            self.ui.painter().circle_filled(at(state.position), radius, paint(session.player(car).ride.rgb(), 1.0));
        }
    }

    /// The part of the screen without a player shows the places and the map.
    fn board(&self, session: &Session, rect: Rect) {
        let h = (rect.width() / 620.0).min(rect.height() / 430.0);
        self.fill(rect, 0.0, paint(palette(session.race.course.biome).sign, 1.0));
        let inner = rect.shrink(14.0 * h);
        self.frame(inner, 14.0 * h, 3.0 * h, paint(WHITE, 1.0));
        self.text(inner.min + vec2(28.0, 40.0) * h, Side::Left, session.id.title(), Type::Slab, 32.0 * h, paint(WHITE, 1.0));
        for (i, car) in session.race.order().into_iter().enumerate() {
            let (player, y) = (session.player(car), 92.0 + 46.0 * i as f32);
            let at = inner.min + vec2(28.0, y) * h;
            self.text(at, Side::Left, ordinal(i + 1), Type::Heavy, 20.0 * h, paint(YELLOW, 1.0));
            self.ui.painter().circle_filled(at + vec2(62.0, 0.0) * h, 9.0 * h, paint(player.ride.rgb(), 1.0));
            self.ui.painter().circle_stroke(at + vec2(62.0, 0.0) * h, 9.0 * h, Stroke::new(1.5 * h, paint(WHITE, 1.0)));
            self.text(at + vec2(84.0, 0.0) * h, Side::Left, &player.name, Type::Heavy, self.fitted(&player.name, Type::Heavy, 22.0 * h, 170.0 * h), paint(WHITE, 1.0));
        }
        let size = (inner.height() - 60.0 * h).min(inner.width() * 0.46);
        self.map(session, Rect::from_center_size(pos2(inner.right() - size * 0.5 - 28.0 * h, inner.center().y), Vec2::splat(size)));
    }

    fn pause(&mut self, session: &mut Session) {
        let k = self.k;
        self.shade(0.5);
        let center = self.area.center();
        self.sign(Rect::from_center_size(center, vec2(520.0, 300.0) * k), YELLOW, INK);
        self.text(center - vec2(0.0, 82.0) * k, Side::Center, "Pause", Type::Slab, 58.0 * k, paint(INK, 1.0));
        if self.main_button(center + vec2(0.0, 10.0) * k, "Continue") {
            session.resume();
        }
        if self.quiet_button(center + vec2(-8.0, 100.0) * k, Side::Right, "Restart").0 {
            session.start_race();
        }
        if self.quiet_button(center + vec2(8.0, 100.0) * k, Side::Left, "Leave the race").0 {
            session.show_biome();
        }
    }

    // The results

    fn results(&mut self, session: &mut Session) {
        let k = self.k;
        self.name_signs(session, session.race.order()[0], &session.shots()[0], self.area);
        let origin = self.area.center() - vec2(640.0, 430.0) * k;
        let at = |x: f32, y: f32| origin + vec2(x, y) * k;
        let (pass, id) = (session.pass, session.id);
        let is_end = pass.opened && id.biome + 1 == Biome::ALL.len();
        let (title, color) = match () {
            _ if is_end => ("You finished the game!".to_string(), GREEN),
            _ if pass.opened => (format!("Next stop: {}", Biome::ALL[id.biome + 1].title()), GREEN),
            _ if pass.beat_time => ("You beat the time!".into(), GREEN),
            _ => ("Almost! Try again".into(), palette(id.biome()).sign),
        };
        let head = Rect::from_min_max(at(560.0, 40.0), at(1240.0, 194.0));
        self.sign(head, color, WHITE);
        self.text(at(900.0, 98.0), Side::Center, &title, Type::Slab, self.fitted(&title, Type::Slab, 54.0 * k, 620.0 * k), paint(WHITE, 1.0));
        let detail = match () {
            _ if is_end => "All 10 biomes are complete. Great driving!".to_string(),
            _ if pass.by_wins => "Each racer has a win in this biome.".into(),
            _ if pass.opened => "You beat the time in all 5 races.".into(),
            _ => format!("{}. The time to beat was {}.", id.title(), clock(id.target())),
        };
        self.text(at(900.0, 152.0), Side::Center, &detail, Type::Heavy, 21.0 * k, paint(YELLOW, 1.0));

        let count = session.results.len();
        let board = Rect::from_min_size(at(600.0, 226.0), vec2(600.0, 58.0 * count as f32 + 30.0) * k);
        self.sign(board, WHITE, INK);
        let winners = &session.settings.progress.biomes[id.biome].winners;
        for (i, result) in session.results.iter().enumerate() {
            let y = board.top() + (44.0 + 58.0 * i as f32) * k;
            let x = |x: f32| board.left() + x * k;
            let ride = session.settings.players[result.player].ride;
            if i % 2 == 0 {
                self.fill(Rect::from_min_max(pos2(x(16.0), y - 27.0 * k), pos2(x(584.0), y + 27.0 * k)), 7.0 * k, paint(INK, 0.06));
            }
            self.text(pos2(x(34.0), y), Side::Left, ordinal(i + 1), Type::Slab, 30.0 * k, paint(INK, 1.0));
            self.ui.painter().circle_filled(pos2(x(124.0), y), 13.0 * k, paint(ride.rgb(), 1.0));
            self.ui.painter().circle_stroke(pos2(x(124.0), y), 13.0 * k, Stroke::new(2.0 * k, paint(INK, 0.5)));
            let width = self.text(pos2(x(152.0), y), Side::Left, &result.name, Type::Heavy, 24.0 * k, paint(INK, 1.0));
            if result.is_person && winners.contains(&result.player) {
                self.pen(pos2(x(152.0) + width + 26.0 * k, y), 13.0 * k, paint(hex(0xE0A200), 1.0)).cup();
            } else if !result.is_person {
                self.text(pos2(x(152.0) + width + 10.0 * k, y), Side::Left, "bot", Type::Body, 17.0 * k, paint(SOFT, 1.0));
            }
            let time = result.time.map_or("Did not finish".into(), clock);
            let is_good = result.is_person && result.time.is_some_and(|t| t <= id.target());
            self.text(pos2(x(530.0), y), Side::Right, &time, Type::Heavy, 23.0 * k, paint(if is_good { GREEN } else { INK }, 1.0));
            if is_good {
                self.pen(pos2(x(556.0), y), 10.0 * k, paint(GREEN, 1.0)).check();
            }
        }

        let label = match session.next() {
            Some(next) if next == id => "Try again",
            Some(next) if next.biome != id.biome => "Go to the next biome",
            Some(_) => "Next race",
            None => "Choose a race",
        };
        if self.main_button(at(640.0, 797.0), label) {
            session.go_on();
        } else if session.phase == Phase::Results {
            if self.quiet_button(at(40.0, 797.0), Side::Left, "Change players").0 {
                session.show_players();
            }
            if session.phase == Phase::Results && session.next() != Some(id) && self.quiet_button(at(1240.0, 797.0), Side::Right, "Race again").0 {
                session.start_race();
            } else if session.phase == Phase::Results && session.next() == Some(id) && self.quiet_button(at(1240.0, 797.0), Side::Right, "Choose a race").0 {
                session.show_biome();
            }
        }
    }
}
