use std::sync::Arc;

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, TextStyle};

pub const SEMIBOLD: &str = "semibold";

pub mod space {
    pub const XS: f32 = 2.0;
    pub const S: f32 = 4.0;
    pub const M: f32 = 8.0;
    pub const L: f32 = 12.0;
    pub const XL: f32 = 16.0;
}

pub const MARGIN: f32 = space::L;
pub const ROW: f32 = 24.0;

pub const WARNING: egui::Color32 = egui::Color32::from_rgb(0xe8, 0xb0, 0x3c);
pub const ERROR: egui::Color32 = egui::Color32::from_rgb(0xe0, 0x55, 0x55);
pub const GOOD: egui::Color32 = egui::Color32::from_rgb(0x5c, 0xc8, 0x6e);

pub mod size {
    pub const TITLE: f32 = 15.0;
    pub const SECTION: f32 = 13.0;
    pub const BODY: f32 = 13.0;
    pub const SMALL: f32 = 11.5;
    pub const ICON: f32 = 15.0;
    pub const ROW_ICON: f32 = 14.0;
}

pub fn apply(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_string(), Arc::new(FontData::from_static(bytes)));
    };
    add("inter", include_bytes!("../assets/fonts/Inter-Regular.ttf"));
    add("inter-semibold", include_bytes!("../assets/fonts/Inter-SemiBold.ttf"));
    add("jetbrains-mono", include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"));
    fonts.font_data.insert(
        "lucide".to_string(),
        Arc::new(FontData::from_static(include_bytes!("../assets/fonts/lucide.ttf")).tweak(egui::FontTweak {
            scale: 1.1,
            y_offset_factor: 0.08,
            ..Default::default()
        })),
    );

    let fallbacks_prop = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let fallbacks_mono = fonts.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    let with = |first: &str, rest: &[String]| -> Vec<String> {
        std::iter::once(first.to_string()).chain(rest.iter().cloned()).collect()
    };
    fonts.families.insert(FontFamily::Proportional, with("inter", &fallbacks_prop));
    fonts.families.insert(FontFamily::Monospace, with("jetbrains-mono", &fallbacks_mono));
    fonts.families.insert(FontFamily::Name(SEMIBOLD.into()), with("inter-semibold", &fallbacks_prop));
    for fam in fonts.families.values_mut() {
        fam.insert(0, "lucide".to_string());
    }
    ctx.set_fonts(fonts);

    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Heading, FontId::new(size::TITLE, FontFamily::Name(SEMIBOLD.into()))),
            (TextStyle::Body, FontId::new(size::BODY, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(size::BODY, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(size::SMALL, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(space::M, space::S);
        style.spacing.button_padding = egui::vec2(space::M, space::S);
        style.spacing.interact_size.y = ROW;
        style.spacing.window_margin = egui::Margin::same(MARGIN as i8);
        style.spacing.menu_margin = egui::Margin::same(space::M as i8);
        style.spacing.indent = space::L + space::XS;
        style.spacing.scroll.floating_allocated_width = style.spacing.scroll.bar_width + space::S;
    });
    set_colors(ctx, None, None);
}

pub fn set_colors(ctx: &egui::Context, accent: Option<Color32>, link: Option<Color32>) {
    let accent = accent.unwrap_or(ACCENT);
    ctx.style_mut_of(egui::Theme::Dark, |s| palette(&mut s.visuals, false, accent, link));
    ctx.style_mut_of(egui::Theme::Light, |s| palette(&mut s.visuals, true, accent, link));
}

pub fn default_link(light: bool) -> Color32 {
    if light { Color32::from_rgb(0, 59, 255) } else { Color32::from_rgb(0, 194, 255) }
}

pub fn ink_on(fill: Color32) -> Color32 {
    let l = mapache_core::colour::linear;
    let lum = 0.2126 * l(fill.r()) + 0.7152 * l(fill.g()) + 0.0722 * l(fill.b());
    if lum > 0.18 { Color32::from_rgb(0x1d, 0x1d, 0x20) } else { Color32::WHITE }
}

pub fn parse_hex(s: &str) -> Option<Color32> {
    mapache_core::colour::hex(s).map(|[r, g, b, _]| Color32::from_rgb(r, g, b))
}

pub fn to_hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

pub fn theme_preference(setting: &str) -> egui::ThemePreference {
    match setting {
        "light" => egui::ThemePreference::Light,
        "system" => egui::ThemePreference::System,
        _ => egui::ThemePreference::Dark,
    }
}

pub fn set_theme(ctx: &egui::Context, setting: &str) {
    ctx.set_theme(theme_preference(setting));
}

pub const ACCENT: Color32 = Color32::BLACK;

pub fn warning(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode { WARNING } else { Color32::from_rgb(0xa8, 0x6a, 0x00) }
}

pub fn problem(ui: &mut egui::Ui, msg: &str) -> egui::Response {
    let c = warning(ui);
    ui.label(egui::RichText::new(crate::i18n::tr_msg(msg)).color(c))
}

pub fn error(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode { ERROR } else { Color32::from_rgb(0xc0, 0x2a, 0x2a) }
}

pub fn good(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode { GOOD } else { Color32::from_rgb(0x1e, 0x8a, 0x35) }
}

pub fn severity(ui: &egui::Ui, s: mapache_validator::Severity) -> (&'static str, Color32) {
    use mapache_validator::Severity as S;
    match s {
        S::Error => ("circle-x", error(ui)),
        S::Warning => ("triangle-alert", warning(ui)),
        S::Info => ("info", ui.visuals().weak_text_color()),
    }
}

pub fn on_accent(ui: &mut egui::Ui) {
    let v = ui.visuals_mut();
    let ink = v.selection.stroke.color;
    v.override_text_color = Some(ink);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
        w.fg_stroke.color = ink;
    }
}

pub fn text_selection(ui: &mut egui::Ui) {
    let v = ui.visuals_mut();
    v.override_text_color = None;
    v.selection.bg_fill = v.hyperlink_color.gamma_multiply(0.45);
    v.selection.stroke.color = v.strong_text_color();
}

pub fn emphasis(ui: &egui::Ui) -> Color32 {
    ui.visuals().strong_text_color()
}

fn palette(v: &mut egui::Visuals, light: bool, accent: Color32, link: Option<Color32>) {
    let grey = |g: u8| Color32::from_gray(if light { 255 - g / 2 - g / 4 + 8 } else { g });
    let (panel, window, faint, sunken) = if light { (grey(43), grey(36), grey(51), Color32::from_gray(252)) } else { (grey(43), grey(58), grey(51), grey(29)) };
    v.panel_fill = panel;
    v.window_fill = window;
    v.faint_bg_color = faint;
    v.extreme_bg_color = sunken;
    v.code_bg_color = sunken;
    v.window_stroke = egui::Stroke::new(1.0, if light { Color32::from_gray(190) } else { grey(75) });
    let shade = |a: u8| Color32::from_black_alpha(if light { a / 2 } else { a });
    v.window_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 12, spread: 0, color: shade(90) };
    v.popup_shadow = egui::epaint::Shadow { offset: [0, 2], blur: 6, spread: 0, color: shade(80) };
    v.window_corner_radius = 6.0.into();
    v.menu_corner_radius = 5.0.into();
    v.selection.bg_fill = accent;
    v.selection.stroke = egui::Stroke::new(1.0, ink_on(accent));
    v.hyperlink_color = link.unwrap_or_else(|| default_link(light));
    let (inactive, hovered, open) = if light {
        (Color32::from_gray(214), Color32::from_gray(200), Color32::from_gray(214))
    } else {
        (grey(61), grey(74), grey(61))
    };
    for (w, fill) in [
        (&mut v.widgets.noninteractive, panel),
        (&mut v.widgets.inactive, inactive),
        (&mut v.widgets.hovered, hovered),
        (&mut v.widgets.active, if light { Color32::from_gray(186) } else { grey(92) }),
        (&mut v.widgets.open, open),
    ] {
        w.corner_radius = 4.0.into();
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
    }
    let text = if light { Color32::from_gray(28) } else { Color32::from_gray(230) };
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, if light { Color32::from_gray(205) } else { grey(36) });
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, text);
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, text);
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, text);
    v.widgets.open.fg_stroke = egui::Stroke::new(1.0, text);
    v.widgets.active.fg_stroke = egui::Stroke::new(1.0, if light { Color32::BLACK } else { Color32::WHITE });
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, if light { Color32::from_gray(150) } else { grey(110) });
    v.text_edit_bg_color = Some(if light { Color32::WHITE } else { grey(32) });
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, if light { Color32::from_gray(185) } else { grey(58) });
}

pub fn strong(text: impl Into<String>, size: f32) -> egui::RichText {
    egui::RichText::new(text).font(FontId::new(size, FontFamily::Name(SEMIBOLD.into())))
}

pub fn scroll<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let out = egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, add);
    let r = out.inner_rect;
    let y = out.state.clamped_offset().y;
    let c = Color32::from_black_alpha(if ui.visuals().dark_mode { 140 } else { 40 });
    let painter = ui.painter_at(r);
    if y > 0.5 {
        shade(&painter, egui::Rect::from_min_size(r.min, egui::vec2(r.width(), space::M)), c, true);
    }
    if y + r.height() < out.content_size.y - 0.5 {
        shade(&painter, egui::Rect::from_min_max(egui::pos2(r.left(), r.bottom() - space::M), r.max), c, false);
    }
    out.inner
}

fn shade(painter: &egui::Painter, r: egui::Rect, c: Color32, down: bool) {
    let (a, b) = if down { (c, Color32::TRANSPARENT) } else { (Color32::TRANSPARENT, c) };
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), a);
    m.colored_vertex(r.right_top(), a);
    m.colored_vertex(r.right_bottom(), b);
    m.colored_vertex(r.left_bottom(), b);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    painter.add(m);
}

pub fn panel_frame(style: &egui::Style) -> egui::Frame {
    egui::Frame::side_top_panel(style).inner_margin(MARGIN)
}

pub fn bar_frame(style: &egui::Style) -> egui::Frame {
    egui::Frame::popup(style).inner_margin(space::S + space::XS)
}

pub fn card_frame(style: &egui::Style) -> egui::Frame {
    egui::Frame::popup(style).fill(window_fill(&style.visuals)).inner_margin(MARGIN)
}

const DARK_WINDOW: u8 = 48;

fn window_fill(v: &egui::Visuals) -> Color32 {
    if v.dark_mode { Color32::from_gray(DARK_WINDOW) } else { v.window_fill }
}

pub fn window_frame(style: &egui::Style) -> egui::Frame {
    egui::Frame::window(style).fill(window_fill(&style.visuals))
}

pub fn dialog_title(ui: &mut egui::Ui, icon: &str, title: &str) {
    ui.label(strong(crate::icons::with(icon, title), size::TITLE));
    ui.add_space(space::S);
    ui.separator();
    ui.add_space(space::M);
}

const MAC_BAR: bool = cfg!(target_os = "macos");

pub fn window<'a>(ctx: &egui::Context, title: impl Into<String>, id: egui::Id) -> Window<'a> {
    let title = title.into();
    Window { w: plain_window(ctx, title.clone(), id), id, title, open: None, mac: MAC_BAR }
}

pub struct Window<'a> {
    w: egui::Window<'a>,
    id: egui::Id,
    title: String,
    open: Option<&'a mut bool>,
    mac: bool,
}

impl<'a> Window<'a> {
    pub fn open(mut self, open: &'a mut bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.w = self.w.collapsible(collapsible);
        self
    }

    pub fn resizable(mut self, resizable: bool) -> Self {
        self.w = self.w.resizable(resizable);
        self
    }

    pub fn default_width(mut self, width: f32) -> Self {
        self.w = self.w.default_width(width);
        self
    }

    pub fn default_height(mut self, height: f32) -> Self {
        self.w = self.w.default_height(height);
        self
    }

    pub fn default_size(mut self, size: impl Into<egui::Vec2>) -> Self {
        self.w = self.w.default_size(size);
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.w = self.w.min_width(width);
        self
    }

    pub fn min_size(mut self, size: impl Into<egui::Vec2>) -> Self {
        self.w = self.w.min_size(size);
        self
    }

    #[cfg(test)]
    fn mac(mut self, mac: bool) -> Self {
        self.mac = mac;
        self
    }

    pub fn show<R>(self, ctx: &egui::Context, add: impl FnOnce(&mut egui::Ui) -> R) -> Option<egui::InnerResponse<Option<R>>> {
        let Window { w, id, title, open, mac } = self;
        if !mac {
            return match open {
                Some(open) => w.open(open),
                None => w,
            }
            .show(ctx, add);
        }
        if open.as_deref() == Some(&false) {
            return None;
        }
        let bar_id = id.with("bar");
        let delta = ctx.input(|i| i.pointer.delta());
        if delta != egui::Vec2::ZERO
            && ctx.read_response(bar_id).is_some_and(|r| r.dragged())
            && let Some(mut s) = egui::AreaState::load(ctx, id)
        {
            s.set_left_top_pos(s.left_top_pos() + delta);
            ctx.memory_mut(|m| m.areas_mut().set_state(egui::LayerId::new(egui::Order::Middle, id), s));
        }
        w.title_bar(false).collapsible(false).movable(false).show(ctx, |ui| {
            bar(ui, &title, None, open, Some(bar_id), true);
            add(ui)
        })
    }
}

pub fn plain_window<'a>(ctx: &egui::Context, title: impl Into<egui::WidgetText>, id: egui::Id) -> egui::Window<'a> {
    let w = egui::Window::new(title).id(id).frame(window_frame(&ctx.global_style()));
    match egui::AreaState::load(ctx, id) {
        None => w.pivot(egui::Align2::CENTER_CENTER).default_pos(ctx.content_rect().center()),
        Some(s) if s.pivot != egui::Align2::LEFT_TOP && s.size.is_none() => w.pivot(s.pivot),
        Some(mut s) if s.pivot != egui::Align2::LEFT_TOP => {
            let left_top = s.rect().min;
            s.pivot = egui::Align2::LEFT_TOP;
            s.set_left_top_pos(left_top);
            ctx.memory_mut(|m| m.areas_mut().set_state(egui::LayerId::new(egui::Order::Middle, id), s));
            w
        }
        Some(_) => w,
    }
}

pub fn modal<R>(ctx: &egui::Context, id: impl std::hash::Hash + std::fmt::Debug, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::ModalResponse<R> {
    egui::Modal::new(egui::Id::unique(id)).frame(card_frame(&ctx.global_style())).show(ctx, add)
}

pub fn user_link(ui: &mut egui::Ui, web: &str, user: &str) -> egui::Response {
    let url = mapache_io::url::user_page(web, user);
    let site = web.trim_start_matches("https://").trim_end_matches('/');
    let color = ui.visuals().hyperlink_color;
    let text = egui::RichText::new(user).color(color);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let fits = ui.painter().layout_no_wrap(user.to_string(), font, color).size().x <= ui.available_width();
    let r = if fits || ui.layout().main_wrap {
        ui.hyperlink_to(text, url)
    } else {
        let r = ui.add(egui::Label::new(text).sense(egui::Sense::click()).truncate()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if r.hovered() {
            ui.painter().hline(r.rect.x_range(), r.rect.bottom(), egui::Stroke::new(1.0, color));
        }
        if r.clicked() || r.middle_clicked() {
            let new_tab = r.middle_clicked() || ui.input(|i| i.modifiers.any());
            ui.ctx().open_url(egui::OpenUrl { url, new_tab });
        }
        r
    };
    r.on_hover_text(crate::i18n::trf("See {user}'s edits and notes on {site}, or send a message", &[("user", &user), ("site", &site)]))
}

pub fn confirm(ctx: &egui::Context, id: &str, icon: &str, title: &str, yes: &str, destroys: bool, body: impl FnOnce(&mut egui::Ui)) -> Option<bool> {
    let mut answer = None;
    let modal = modal(ctx, ("confirm", id), |ui| {
        ui.set_width(ROW * 17.5);
        dialog_title(ui, icon, title);
        body(ui);
        if dialog_buttons(
            ui,
            |ui| ui.button(crate::i18n::tr("Cancel")).clicked(),
            |ui| {
                let text = egui::RichText::new(yes);
                if ui.button(if destroys { text.color(error(ui)) } else { text.strong() }).clicked() {
                    answer = Some(true);
                }
            },
        ) {
            answer = Some(false);
        }
    });
    answer.or_else(|| modal.should_close().then_some(false))
}

pub fn dialog_buttons(ui: &mut egui::Ui, cancel: impl FnOnce(&mut egui::Ui) -> bool, actions: impl FnOnce(&mut egui::Ui)) -> bool {
    ui.add_space(space::M);
    ui.separator();
    ui.add_space(space::S);
    egui::containers::Sides::new().show(ui, cancel, actions).0
}

pub fn header_card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(ROW_RADIUS * 1.5)
        .inner_margin(space::M)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = space::XS;
            add(ui)
        })
        .inner
}

pub fn block_frame(ui: &egui::Ui) -> egui::Frame {
    let line = if ui.visuals().dark_mode { Color32::from_gray(120) } else { Color32::from_gray(170) };
    egui::Frame::new()
        .stroke(egui::Stroke::new(1.0, line))
        .corner_radius(ROW_RADIUS * 1.5)
        .inner_margin(egui::Margin::same(space::M as i8))
}

pub fn toggle_card(ui: &egui::Ui, on: bool) -> egui::Frame {
    let v = ui.visuals();
    let (stroke, fill) = if on {
        (egui::Stroke::new(1.5, if v.dark_mode { Color32::WHITE } else { Color32::BLACK }), v.faint_bg_color)
    } else {
        let line = if v.dark_mode { Color32::from_gray(70) } else { Color32::from_gray(205) };
        (egui::Stroke::new(1.0, line), Color32::TRANSPARENT)
    };
    egui::Frame::new().stroke(stroke).fill(fill).corner_radius(ROW_RADIUS * 1.5).inner_margin(egui::Margin::same(space::M as i8))
}

pub fn pill(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    let v = ui.visuals();
    let (fill, ink) = (v.selection.bg_fill, v.selection.stroke.color);
    pill_in(ui, text, fill, ink)
}

pub fn warning_pill(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    let ink = warning(ui);
    pill_in(ui, text, ink.gamma_multiply(0.18), ink)
}

fn pill_in(ui: &mut egui::Ui, text: impl Into<String>, fill: Color32, ink: Color32) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.into(), egui::FontId::proportional(size::SMALL), ink);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + egui::vec2(space::M * 2.0, space::XS * 2.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, ROW_RADIUS * 2.0, fill);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, ink);
    resp
}

pub fn window_bar(ui: &mut egui::Ui, title: &str, maximized: &mut bool, open: &mut bool) {
    bar(ui, title, Some(maximized), Some(open), None, MAC_BAR);
}

fn bar(ui: &mut egui::Ui, title: &str, maximized: Option<&mut bool>, open: Option<&mut bool>, drag: Option<egui::Id>, mac: bool) {
    let h = ROW + space::S;
    let b = egui::vec2(ROW, ROW);
    let galley = ui.painter().layout_no_wrap(title.to_owned(), egui::FontId::proportional(size::TITLE), ui.visuals().strong_text_color());
    let least = galley.size().x + 2.0 * (2.0 * b.x + space::XS + space::M);
    let width = ui.available_width().max(least);
    let (rect, resp) = match drag {
        Some(id) => {
            let rect = ui.allocate_exact_size(egui::vec2(width, h), egui::Sense::hover()).0;
            (rect, ui.interact(rect, id, egui::Sense::click_and_drag()))
        }
        None => ui.allocate_exact_size(egui::vec2(width, h), egui::Sense::click()),
    };
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, ui.visuals().strong_text_color());
    let tip = |max: bool| if max { crate::i18n::tr("Restore") } else { crate::i18n::tr("Maximize") };
    let mut toggle = resp.double_clicked();
    if mac {
        let dots = mac_dots(ui, rect, open.is_some(), maximized.as_deref().copied());
        toggle |= dots.1.is_some_and(|r| r.on_hover_text(tip(maximized.as_deref() == Some(&true))).clicked());
        if let Some(open) = open
            && dots.0.is_some_and(|r| r.on_hover_text(crate::i18n::tr("Close")).clicked())
        {
            *open = false;
        }
    } else {
        let icon = |ui: &mut egui::Ui, r: egui::Rect, name: &str, tip: &str| ui.put(r, egui::Button::new(egui::RichText::new(crate::icons::icon(name)).size(size::ICON)).frame(false)).on_hover_text(tip).clicked();
        let mut at = egui::Rect::from_center_size(egui::pos2(rect.right() - b.x / 2.0, rect.center().y), b);
        if let Some(open) = open {
            if icon(ui, at, "x", crate::i18n::tr("Close")) {
                *open = false;
            }
            at = at.translate(egui::vec2(-b.x - space::XS, 0.0));
        }
        if let Some(&max) = maximized.as_deref() {
            toggle |= icon(ui, at, if max { "minimize-2" } else { "maximize-2" }, tip(max));
        }
    }
    if toggle && let Some(max) = maximized {
        *max = !*max;
    }
    ui.separator();
}

const MAC_DOT: f32 = 12.0;
const MAC_DOT_STEP: f32 = 20.0;

fn mac_dots(ui: &mut egui::Ui, rect: egui::Rect, close: bool, maximized: Option<bool>) -> (Option<egui::Response>, Option<egui::Response>) {
    let r = MAC_DOT / 2.0;
    let first = egui::pos2(rect.left() + r + 1.0, rect.center().y);
    let count = close as usize + maximized.is_some() as usize;
    let group = egui::Rect::from_min_max(first - egui::vec2(r, r), first + egui::vec2(r + MAC_DOT_STEP * count.saturating_sub(1) as f32, r));
    let symbols = ui.rect_contains_pointer(group.expand(2.0));
    let mut at = first;
    let mut dot = |ui: &mut egui::Ui, salt: &str, fill: Color32, ink: Color32, symbol: &dyn Fn(&egui::Painter, egui::Pos2, Color32)| {
        let resp = ui.interact(egui::Rect::from_center_size(at, egui::Vec2::splat(MAC_DOT + 2.0)), ui.scope_id().with(salt), egui::Sense::click());
        let fill = if resp.is_pointer_button_down_on() { darker(fill, 0.8) } else { fill };
        ui.painter().circle(at, r, fill, egui::Stroke::new(0.5, darker(fill, 0.85)));
        if symbols {
            symbol(ui.painter(), at, ink);
        }
        at.x += MAC_DOT_STEP;
        resp
    };
    let close = close.then(|| {
        dot(ui, "mac close", Color32::from_rgb(255, 95, 87), Color32::from_rgb(77, 0, 0), &|p, c, ink| {
            let d = egui::vec2(2.5, 2.5);
            let stroke = egui::Stroke::new(1.2, ink);
            p.line_segment([c - d, c + d], stroke);
            p.line_segment([c + egui::vec2(-d.x, d.y), c + egui::vec2(d.x, -d.y)], stroke);
        })
    });
    let max = maximized.map(|max| {
        dot(ui, "mac maximize", Color32::from_rgb(40, 200, 64), Color32::from_rgb(0, 80, 0), &|p, c, ink| {
            for s in [-1.0, 1.0] {
                let (corner, leg) = if max { (c + egui::vec2(0.6, 0.6) * s, 4.0 * s) } else { (c + egui::vec2(3.2, 3.2) * s, -4.6 * s) };
                let points = vec![corner, corner + egui::vec2(leg, 0.0), corner + egui::vec2(0.0, leg)];
                p.add(egui::Shape::convex_polygon(points, ink, egui::Stroke::NONE));
            }
        })
    });
    (close, max)
}

fn darker(c: Color32, f: f32) -> Color32 {
    let m = |v: u8| (v as f32 * f) as u8;
    Color32::from_rgb(m(c.r()), m(c.g()), m(c.b()))
}

pub fn panel_title(ui: &mut egui::Ui, title: impl Into<String>, right: impl FnOnce(&mut egui::Ui)) {
    header(ui, strong(title, size::TITLE), None, right);
    ui.add_space(space::S);
}

pub fn group_title(ui: &mut egui::Ui, title: impl Into<String>, about: Option<&str>) {
    ui.horizontal(|ui| {
        ui.label(strong(title, size::TITLE));
        if let Some(a) = about {
            info(ui, a);
        }
    });
    ui.add_space(space::M);
}

pub fn info(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    let text = text.into();
    let i = egui::RichText::new(crate::icons::icon("info")).size(size::ROW_ICON).color(ui.visuals().weak_text_color());
    ui.add(egui::Label::new(i).sense(egui::Sense::hover()).selectable(false)).on_hover_ui(|ui| {
        ui.set_max_width(ROW * 14.0);
        ui.label(text);
    })
}

pub fn more(ui: &mut egui::Ui, id: &str) -> bool {
    let open = is_open(id, false);
    let color = if open { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
    let i = egui::RichText::new(crate::icons::icon("ellipsis")).size(size::ROW_ICON).color(color);
    let tip = if open { crate::i18n::tr("Show less") } else { crate::i18n::tr("Show more") };
    let r = ui.add(egui::Label::new(i).sense(egui::Sense::click()).selectable(false)).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip);
    if r.clicked() {
        set_open(id, !open);
        return !open;
    }
    open
}

pub fn more_text(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.spacing_mut().indent = space::L;
    ui.indent(ui.next_auto_id(), |ui| {
        ui.add(egui::Label::new(hint(text)).wrap());
    });
}

pub fn indent_marked(ui: &mut egui::Ui, id: impl egui::AsIdSalt, add: impl FnOnce(&mut egui::Ui, &mut Vec<egui::Rect>)) {
    let mut rows = Vec::new();
    let left = ui.indent(id, |ui| {
        add(ui, &mut rows);
        ui.max_rect().left()
    });
    let x = left.inner - 0.5 * ui.spacing().indent;
    for r in rows {
        ui.painter().circle_filled(egui::pos2(x, r.center().y), 3.0, ui.visuals().weak_text_color());
    }
}

pub fn group_gap(ui: &mut egui::Ui) {
    ui.add_space(space::L);
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, ui.visuals().widgets.noninteractive.bg_stroke);
    ui.add_space(space::L);
}

pub fn section_title(ui: &mut egui::Ui, title: impl Into<String>, count: Option<usize>, right: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(space::M);
    header(ui, strong(title, size::SECTION), count, right);
}

pub fn section_title_info(ui: &mut egui::Ui, title: impl Into<String>, about: &str) {
    ui.add_space(space::M);
    info_header(ui, title, about);
}

pub fn section_info_after_rule(ui: &mut egui::Ui, title: impl Into<String>, about: &str) {
    group_gap(ui);
    info_header(ui, title, about);
}

fn info_header(ui: &mut egui::Ui, title: impl Into<String>, about: &str) {
    ui.horizontal(|ui| {
        ui.set_min_height(ROW);
        ui.label(strong(title, size::SECTION));
        info(ui, about);
    });
}

pub fn section_after_rule(ui: &mut egui::Ui, title: impl Into<String>, count: Option<usize>, right: impl FnOnce(&mut egui::Ui)) {
    group_gap(ui);
    header(ui, strong(title, size::SECTION), count, right);
}

pub fn collapsible(ui: &mut egui::Ui, id: &str, title: impl Into<String>, count: Option<usize>, right: impl FnOnce(&mut egui::Ui)) -> bool {
    collapsible_with(ui, id, title, count, true, right)
}

#[derive(Default)]
struct Folds {
    open: std::collections::BTreeMap<String, bool>,
    changed: bool,
}

fn folds() -> std::sync::MutexGuard<'static, Folds> {
    static F: std::sync::OnceLock<std::sync::Mutex<Folds>> = std::sync::OnceLock::new();
    F.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

pub fn load_folds(open: std::collections::BTreeMap<String, bool>) {
    *folds() = Folds { open, changed: false };
}

pub fn take_folds() -> Option<std::collections::BTreeMap<String, bool>> {
    let mut f = folds();
    std::mem::take(&mut f.changed).then(|| f.open.clone())
}

#[derive(Default)]
struct Prefs {
    values: std::collections::BTreeMap<String, serde_json::Value>,
    changed: bool,
}

fn prefs() -> std::sync::MutexGuard<'static, Prefs> {
    static P: std::sync::OnceLock<std::sync::Mutex<Prefs>> = std::sync::OnceLock::new();
    P.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

pub fn load_prefs(values: std::collections::BTreeMap<String, serde_json::Value>) {
    *prefs() = Prefs { values, changed: false };
}

pub fn take_prefs() -> Option<std::collections::BTreeMap<String, serde_json::Value>> {
    let mut p = prefs();
    std::mem::take(&mut p.changed).then(|| p.values.clone())
}

pub fn pref<T: serde::de::DeserializeOwned>(id: &str) -> Option<T> {
    prefs().values.get(id).and_then(|v| serde_json::from_value(v.clone()).ok())
}

pub fn set_pref<T: serde::Serialize>(id: &str, value: &T) {
    let Ok(v) = serde_json::to_value(value) else { return };
    let mut p = prefs();
    if p.values.get(id) != Some(&v) {
        p.values.insert(id.to_string(), v);
        p.changed = true;
    }
}

pub fn is_open(id: &str, default: bool) -> bool {
    folds().open.get(id).copied().unwrap_or(default)
}

pub fn set_open(id: &str, open: bool) {
    let mut f = folds();
    if f.open.get(id) != Some(&open) {
        f.open.insert(id.to_string(), open);
        f.changed = true;
    }
}

pub fn collapsible_with(ui: &mut egui::Ui, id: &str, title: impl Into<String>, count: Option<usize>, open: bool, right: impl FnOnce(&mut egui::Ui)) -> bool {
    let open = is_open(id, open);
    ui.add_space(space::S);
    let w = ui.available_width();
    let mut clicked = false;
    ui.allocate_ui_with_layout(egui::vec2(w, ROW), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.set_min_size(egui::vec2(w, ROW));
        let hot = ui.rect_contains_pointer(ui.max_rect());
        let bg = if hot { ui.visuals().widgets.hovered.weak_bg_fill } else { ui.visuals().faint_bg_color };
        ui.painter().rect_filled(ui.max_rect(), ROW_RADIUS, bg);
        ui.spacing_mut().item_spacing.x = space::S;
        ui.add_space(space::XS);
        right(ui);
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add_space(space::XS);
            let click = |ui: &mut egui::Ui, label: egui::Label| ui.add(label.sense(egui::Sense::click()).selectable(false)).clicked();
            clicked |= click(ui, egui::Label::new(egui::RichText::new(crate::icons::icon(if open { "chevron-down" } else { "chevron-right" })).size(size::ROW_ICON).weak()));
            clicked |= click(ui, egui::Label::new(strong(title, size::SECTION)).truncate());
            if let Some(n) = count {
                clicked |= click(ui, egui::Label::new(hint(n.to_string())));
            }
        });
    });
    let open = if clicked {
        set_open(id, !open);
        !open
    } else {
        open
    };
    if open {
        ui.add_space(space::XS);
    }
    open
}

pub fn switch(ui: &mut egui::Ui, on: &mut bool, left: impl Into<String>, right: impl Into<String>) -> egui::Response {
    let h = size::BODY + 1.0;
    let track = egui::vec2(h * 1.75, h);
    let before = *on;
    let (strong, weak) = (ui.visuals().strong_text_color(), ui.visuals().weak_text_color());
    let name = |text: String, chosen: bool| egui::Label::new(egui::RichText::new(text).color(if chosen { strong } else { weak })).sense(egui::Sense::click()).selectable(false);
    let (left, right) = (left.into(), right.into());
    let info = format!("{left} / {right}");
    let inner = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = space::S + space::XS;
        let a = ui.add(name(left, !*on));
        let (rect, t) = ui.allocate_exact_size(track, egui::Sense::click());
        let b = ui.add(name(right, *on));
        if a.clicked() {
            *on = false;
        }
        if b.clicked() {
            *on = true;
        }
        if t.clicked() {
            *on = !*on;
        }
        if ui.is_rect_visible(rect) {
            let x = egui::lerp((rect.left() + h / 2.0)..=(rect.right() - h / 2.0), ui.ctx().animate_bool_responsive(t.id, *on));
            let v = ui.style().interact(&t);
            let p = ui.painter();
            p.rect(rect, h / 2.0, ui.visuals().widgets.inactive.bg_fill, v.bg_stroke, egui::StrokeKind::Inside);
            p.circle_filled(egui::pos2(x, rect.center().y), h / 2.0 - 2.0, ui.visuals().selection.bg_fill);
        }
        a.union(t).union(b)
    });
    let mut resp = inner.inner;
    if *on != before {
        resp.mark_changed();
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), *on, &info));
    resp
}

fn header(ui: &mut egui::Ui, title: egui::RichText, count: Option<usize>, right: impl FnOnce(&mut egui::Ui)) {
    let w = ui.available_width();
    ui.allocate_ui_with_layout(egui::vec2(w, ROW), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.set_min_size(egui::vec2(w, ROW));
        right(ui);
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let full = title.text().to_string();
            ui.add(egui::Label::new(title).truncate()).on_hover_text(full);
            if let Some(n) = count {
                ui.label(hint(n.to_string()));
            }
        });
    });
}

pub fn virtual_rows(ui: &mut egui::Ui, row_h: f32, n: usize, row: impl FnMut(&mut egui::Ui, usize)) {
    virtual_rows_to(ui, row_h, n, None, row);
}

pub fn virtual_rows_to(ui: &mut egui::Ui, row_h: f32, n: usize, to: Option<usize>, mut row: impl FnMut(&mut egui::Ui, usize)) {
    if n == 0 {
        return;
    }
    let gap = ui.spacing().item_spacing.y;
    let step = row_h + gap;
    let w = ui.available_width();
    let top = ui.cursor().top();
    if let Some(i) = to.filter(|&i| i < n) {
        let at = egui::Rect::from_min_size(egui::pos2(ui.cursor().left(), top + i as f32 * step), egui::vec2(w, row_h));
        ui.scroll_to_rect(at, Some(egui::Align::Center));
    }
    let clip = ui.clip_rect();
    let first = (((clip.top() - top) / step).floor().max(0.0) as usize).min(n);
    let last = ((((clip.bottom() - top) / step).ceil().max(0.0) as usize) + 1).min(n).max(first);
    if first > 0 {
        ui.allocate_space(egui::vec2(w, first as f32 * step - gap));
    }
    for i in first..last {
        ui.allocate_ui_with_layout(egui::vec2(w, row_h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_size(egui::vec2(w, row_h));
            row(ui, i);
        });
    }
    if last < n {
        ui.allocate_space(egui::vec2(w, (n - last) as f32 * step - gap));
    }
}

#[derive(Clone, Copy)]
pub enum Col {
    Fixed(f32),
    Share(f32),
}

pub fn col_width(ui: &egui::Ui, texts: &[&str], button: bool) -> f32 {
    let pad = if button { ui.spacing().button_padding.x * 2.0 + ui.visuals().widgets.inactive.bg_stroke.width * 2.0 + space::S } else { 0.0 };
    let font = egui::TextStyle::Body.resolve(ui.style());
    texts.iter().map(|t| ui.painter().layout_no_wrap(t.to_string(), font.clone(), Color32::WHITE).size().x + pad).fold(0.0, f32::max).ceil()
}

pub fn table(ui: &mut egui::Ui, id: &str, cols: &[Col], header: &[String], rows: usize, mut cell: impl FnMut(&mut egui::Ui, usize, usize)) {
    let (gap, pad) = (space::M, space::S);
    let full = ui.available_width();
    let fixed: f32 = cols.iter().map(|c| if let Col::Fixed(w) = c { *w } else { 0.0 }).sum();
    let shares: f32 = cols.iter().map(|c| if let Col::Share(s) = c { *s } else { 0.0 }).sum();
    let left = (full - fixed - gap * cols.len().saturating_sub(1) as f32 - pad * 2.0).max(0.0);
    let widths: Vec<f32> = cols.iter().map(|c| match c {
        Col::Fixed(w) => *w,
        Col::Share(s) => left * s / shares.max(f32::EPSILON),
    }).collect();
    let line = |ui: &mut egui::Ui, h: f32, fill: Option<Color32>, salt: usize, add: &mut dyn FnMut(&mut egui::Ui, usize)| {
        let rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(full, h));
        if let Some(f) = fill {
            ui.painter().rect_filled(rect, ROW_RADIUS, f);
        }
        let mut x = rect.left() + pad;
        for (c, w) in widths.iter().enumerate() {
            let at = egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(*w, h));
            let mut cu = ui.new_child(egui::UiBuilder::new().id_salt((id, salt, c)).max_rect(at).layout(egui::Layout::left_to_right(egui::Align::Center)));
            cu.set_clip_rect(at.intersect(ui.clip_rect()));
            add(&mut cu, c);
            x += w + gap;
        }
        ui.advance_cursor_after_rect(rect);
    };
    line(ui, ROW, None, usize::MAX, &mut |ui, c| {
        if let Some(h) = header.get(c) {
            ui.label(hint(h.as_str()));
        }
    });
    let rule = ui.cursor().top();
    ui.painter().hline(ui.cursor().left()..=ui.cursor().left() + full, rule, ui.visuals().widgets.noninteractive.bg_stroke);
    let stripe = ui.visuals().faint_bg_color;
    for r in 0..rows {
        line(ui, ROW, (r % 2 == 1).then_some(stripe), r, &mut |ui, c| cell(ui, r, c));
    }
}

pub fn commit_field(ui: &mut egui::Ui, id: egui::Id, shown: &str, add: impl FnOnce(&mut egui::Ui, &mut String) -> egui::Response) -> Option<String> {
    let typed: Option<(String, String)> = ui.data(|d| d.get_temp(id)).filter(|(over, _): &(String, String)| over == shown);
    let mut buf = typed.map_or_else(|| shown.to_string(), |(_, b)| b);
    let r = add(ui, &mut buf);
    let focused = r.has_focus();
    let escaped = ui.input(|i| i.key_pressed(egui::Key::Escape));
    let done = r.lost_focus() && !escaped && buf.trim() != shown;
    ui.data_mut(|d| {
        if focused {
            d.insert_temp(id, (shown.to_string(), buf.clone()));
        } else {
            d.remove::<(String, String)>(id);
        }
    });
    done.then(|| buf.trim().to_string())
}

pub fn ellipsize(s: &str, n: usize) -> String {
    if s.chars().count() > n { s.chars().take(n.saturating_sub(1)).chain(['…']).collect() } else { s.to_string() }
}

pub fn icon_button(ui: &mut egui::Ui, icon: &str) -> egui::Response {
    icon_button_if(ui, true, icon)
}

pub fn icon_button_if(ui: &mut egui::Ui, on: bool, icon: &str) -> egui::Response {
    ui.add_enabled(on, egui::Button::new(crate::icons::icon(icon)).frame(false))
}

pub fn row_icon_button_if(ui: &mut egui::Ui, on: bool, icon: &str) -> egui::Response {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = egui::vec2(space::XS + 1.0, 1.0);
        ui.add_enabled(on, egui::Button::new(crate::icons::icon(icon)).frame(true).frame_when_inactive(false))
    })
    .inner
}

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn tint(opacity: f32) -> Color32 {
    Color32::from_white_alpha((opacity.clamp(0.0, 1.0) * 255.0).round() as u8)
}

pub fn turned_origin(centre: egui::Pos2, size: egui::Vec2, angle: f32) -> egui::Pos2 {
    centre - egui::emath::Rot2::from_angle(angle) * (size / 2.0)
}

pub fn turned(g: Arc<egui::Galley>, centre: egui::Pos2, angle: f32, color: Color32) -> egui::Shape {
    egui::Shape::Text(egui::epaint::TextShape::new(turned_origin(centre, g.size(), angle), g, color).with_angle(angle))
}

pub fn hint(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).weak().size(size::SMALL)
}

pub const ROW_RADIUS: f32 = 4.0;

pub fn row(ui: &mut egui::Ui, h: f32, selected: bool) -> (egui::Rect, egui::Response) {
    row_sized(ui, egui::vec2(ui.available_width(), h), selected, false)
}

pub fn row_sized(ui: &mut egui::Ui, size: egui::Vec2, selected: bool, soft: bool) -> (egui::Rect, egui::Response) {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let v = ui.visuals();
    if selected {
        let fill = if soft { v.selection.bg_fill.gamma_multiply(0.28) } else { v.selection.bg_fill };
        ui.painter().rect_filled(rect, ROW_RADIUS, fill);
    } else if ui.rect_contains_pointer(rect) {
        ui.painter().rect_filled(rect, ROW_RADIUS, v.widgets.hovered.weak_bg_fill);
    }
    (rect, resp)
}

pub fn list_row(ui: &mut egui::Ui, selected: bool, text: &str, weak: bool) -> egui::Response {
    list_row_note(ui, selected, text, "", weak)
}

pub fn list_row_note(ui: &mut egui::Ui, selected: bool, text: &str, note: &str, weak: bool) -> egui::Response {
    let (rect, resp) = row(ui, ROW, selected);
    let v = ui.visuals();
    let color = if selected {
        v.selection.stroke.color
    } else if weak {
        v.weak_text_color()
    } else {
        v.text_color()
    };
    let font = FontId::proportional(size::BODY);
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font.clone(), color);
    if !note.is_empty() {
        job.append(&format!(" · {note}"), 0.0, egui::TextFormat::simple(font, v.weak_text_color()));
    }
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 2.0 * space::M);
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let pos = egui::pos2(rect.left() + space::M, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(pos, galley, color);
    resp
}

const STEP_ARROW: f32 = 14.0;
const STEP_DELAY: f64 = 0.4;
const STEP_EVERY: f64 = 0.06;

pub struct Number<'a, N: egui::emath::Numeric> {
    value: &'a mut N,
    step: f64,
    range: Option<std::ops::RangeInclusive<f64>>,
    speed: Option<f64>,
    suffix: String,
    decimals: Option<usize>,
    formatter: Option<Box<dyn 'a + Fn(f64, std::ops::RangeInclusive<usize>) -> String>>,
    parser: Option<Box<dyn 'a + Fn(&str) -> Option<f64>>>,
}

impl<'a, N: egui::emath::Numeric> Number<'a, N> {
    pub fn new(value: &'a mut N) -> Self {
        Number { value, step: 1.0, range: None, speed: None, suffix: String::new(), decimals: None, formatter: None, parser: None }
    }
    pub fn range<M: egui::emath::Numeric>(mut self, range: std::ops::RangeInclusive<M>) -> Self {
        self.range = Some(range.start().to_f64()..=range.end().to_f64());
        self
    }
    pub fn speed(mut self, speed: impl Into<f64>) -> Self {
        self.speed = Some(speed.into());
        self
    }
    pub fn suffix(mut self, suffix: impl ToString) -> Self {
        self.suffix = suffix.to_string();
        self
    }
    pub fn fixed_decimals(mut self, decimals: usize) -> Self {
        self.decimals = Some(decimals);
        self
    }
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }
    pub fn formatter(mut self, f: impl 'a + Fn(f64, std::ops::RangeInclusive<usize>) -> String) -> Self {
        self.formatter = Some(Box::new(f));
        self
    }
    pub fn parser(mut self, f: impl 'a + Fn(&str) -> Option<f64>) -> Self {
        self.parser = Some(Box::new(f));
        self
    }
}

impl<N: egui::emath::Numeric> egui::Widget for Number<'_, N> {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let Number { value, step, range, speed, suffix, decimals, formatter, parser } = self;
        let (lo, hi) = range.as_ref().map_or((f64::NEG_INFINITY, f64::INFINITY), |r| (*r.start(), *r.end()));
        let mut drag = egui::DragValue::new(&mut *value).suffix(suffix);
        if let Some(r) = range {
            drag = drag.range(r);
        }
        if let Some(s) = speed {
            drag = drag.speed(s);
        }
        if let Some(d) = decimals {
            drag = drag.fixed_decimals(d);
        }
        if let Some(f) = formatter {
            drag = drag.custom_formatter(f);
        }
        if let Some(p) = parser {
            drag = drag.custom_parser(p);
        }
        let mut resp = ui
            .scope(|ui| {
                let s = ui.spacing_mut();
                s.button_padding.x += STEP_ARROW;
                s.interact_size.x += 2.0 * STEP_ARROW;
                ui.add(drag)
            })
            .inner;
        if resp.has_focus() {
            return resp;
        }
        let now = value.to_f64();
        let mut steps = 0i32;
        for (dir, side) in [(-1i32, "less"), (1, "more")] {
            let r = resp.rect;
            let rect = if dir < 0 { egui::Rect::from_min_max(r.min, egui::pos2(r.min.x + STEP_ARROW, r.max.y)) } else { egui::Rect::from_min_max(egui::pos2(r.max.x - STEP_ARROW, r.min.y), r.max) };
            let can = if dir < 0 { now > lo } else { now < hi };
            let id = resp.id.with(side);
            let arrow = ui.interact(rect, id, egui::Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::Default);
            if can {
                steps += dir * held_steps(ui, &arrow);
            }
            let v = ui.visuals();
            if can && arrow.hovered() {
                let w = v.widgets.hovered;
                let round = w.corner_radius;
                let corners = if dir < 0 { egui::CornerRadius { nw: round.nw, sw: round.sw, ..Default::default() } } else { egui::CornerRadius { ne: round.ne, se: round.se, ..Default::default() } };
                ui.painter().rect_filled(rect.shrink(w.bg_stroke.width), corners, w.bg_fill);
            }
            if arrow.hovered() {
                let w = v.widgets.hovered;
                ui.painter().rect_stroke(resp.rect, w.corner_radius, w.bg_stroke, egui::StrokeKind::Inside);
            }
            let colour = if !can || !ui.is_enabled() { v.weak_text_color().gamma_multiply(0.4) } else if arrow.hovered() { v.strong_text_color() } else { v.weak_text_color() };
            let (c, h) = (rect.center(), 3.5);
            let tip = egui::pos2(c.x + dir as f32 * h / 2.0, c.y);
            let back = c.x - dir as f32 * h / 2.0;
            ui.painter().add(egui::Shape::line(vec![egui::pos2(back, c.y - h), tip, egui::pos2(back, c.y + h)], egui::Stroke::new(1.5, colour)));
            resp = resp.union(arrow);
        }
        if steps != 0 {
            let times = if ui.input(|i| i.modifiers.shift) { 10.0 } else { 1.0 };
            let next = ((now + steps as f64 * step * times).clamp(lo, hi) * 1e6).round() / 1e6;
            if next != now {
                *value = N::from_f64(next);
                resp.mark_changed();
            }
        }
        resp
    }
}

fn held_steps(ui: &egui::Ui, arrow: &egui::Response) -> i32 {
    let id = arrow.id;
    if !arrow.is_pointer_button_down_on() {
        ui.data_mut(|d| d.remove::<u32>(id));
        return 0;
    }
    let (now, start) = ui.input(|i| (i.time, i.pointer.press_start_time()));
    let held = now - start.unwrap_or(now);
    let due = 1 + if held > STEP_DELAY { ((held - STEP_DELAY) / STEP_EVERY) as u32 + 1 } else { 0 };
    let done = ui.data(|d| d.get_temp::<u32>(id)).unwrap_or(0);
    ui.data_mut(|d| d.insert_temp(id, due));
    ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(STEP_EVERY));
    due.saturating_sub(done) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput, pos2};

    #[test]
    fn system_theme_follows_the_computer() {
        let ctx = egui::Context::default();
        let theme_when = |ctx: &egui::Context, system: egui::Theme| {
            ctx.run_ui(RawInput { system_theme: Some(system), ..Default::default() }, |_| {}).textures_delta.clear();
            ctx.theme()
        };
        set_theme(&ctx, "system");
        assert_eq!(theme_when(&ctx, egui::Theme::Light), egui::Theme::Light);
        assert_eq!(theme_when(&ctx, egui::Theme::Dark), egui::Theme::Dark, "changes when the computer does");
        set_theme(&ctx, "dark");
        assert_eq!(theme_when(&ctx, egui::Theme::Light), egui::Theme::Dark, "a theme chosen stays");
        set_theme(&ctx, "");
        assert_eq!(theme_when(&ctx, egui::Theme::Light), egui::Theme::Dark, "dark by default");
    }

    fn window_frame_with(ctx: &egui::Context, open: &mut bool, mac: bool, resizable: bool, title: &str, events: Vec<Event>) -> egui::Rect {
        let input = RawInput { events, screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };
        let mut rect = egui::Rect::NOTHING;
        let mut out = ctx.run_ui(input, |ui| {
            let w = window(ui.ctx(), title, egui::Id::unique("test window")).open(open).resizable(resizable).mac(mac);
            let w = if resizable { w.default_size([300.0, 200.0]) } else { w };
            if let Some(r) = w.show(ui.ctx(), |ui| ui.label("Some text") | ui.allocate_response(egui::vec2(0.0, 100.0), egui::Sense::hover())) {
                rect = r.response.rect;
            }
        });
        out.textures_delta.clear();
        rect
    }

    fn press(at: egui::Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
    }

    fn click_window(ctx: &egui::Context, open: &mut bool, mac: bool, at: egui::Pos2) -> egui::Rect {
        window_frame_with(ctx, open, mac, true, "Title", vec![Event::PointerMoved(at), press(at, true)]);
        window_frame_with(ctx, open, mac, true, "Title", vec![press(at, false)]);
        window_frame_with(ctx, open, mac, true, "Title", vec![Event::PointerGone])
    }

    fn bar_points(ctx: &egui::Context, rect: egui::Rect, mac: bool) -> (egui::Pos2, egui::Pos2) {
        let style = ctx.global_style();
        let m = window_frame(&style).inner_margin;
        if mac {
            let y = rect.top() + m.top as f32 + (ROW + space::S) / 2.0;
            (pos2(rect.left() + m.left as f32 + MAC_DOT / 2.0 + 1.0, y), pos2(rect.center().x, y))
        } else {
            let heading = ctx.fonts_mut(|f| f.row_height(&TextStyle::Heading.resolve(&style)));
            let y = rect.top() + m.top as f32 + heading / 2.0;
            (pos2(rect.right() - m.right as f32 - heading / 2.0, y), pos2(rect.center().x, y))
        }
    }

    #[test]
    fn on_macos_a_window_closes_from_the_red_dot_at_its_top_left() {
        for mac in [true, false] {
            let ctx = egui::Context::default();
            let mut open = true;
            for _ in 0..3 {
                window_frame_with(&ctx, &mut open, mac, true, "Title", Vec::new());
            }
            let rect = window_frame_with(&ctx, &mut open, mac, true, "Title", Vec::new());
            let (close, _) = bar_points(&ctx, rect, mac);
            let (other, _) = bar_points(&ctx, rect, !mac);
            click_window(&ctx, &mut open, mac, pos2(other.x, close.y));
            assert!(open, "mac {mac}: the other side doesn't close it");
            click_window(&ctx, &mut open, mac, close);
            assert!(!open, "mac {mac}: its close closes it");
        }
    }

    #[test]
    fn macos_bar_moves_the_window_and_the_rest_of_it_doesnt() {
        let ctx = egui::Context::default();
        let mut open = true;
        let mut show = |events| window_frame_with(&ctx, &mut open, true, true, "Title", events);
        for _ in 0..3 {
            show(Vec::new());
        }
        let drag = |show: &mut dyn FnMut(Vec<Event>) -> egui::Rect, from: egui::Pos2| {
            show(vec![Event::PointerMoved(from), press(from, true)]);
            let mut at = from;
            for _ in 0..5 {
                at += egui::vec2(10.0, 6.0);
                show(vec![Event::PointerMoved(at)]);
            }
            show(vec![press(at, false)]);
            show(vec![Event::PointerGone])
        };
        let before = show(Vec::new());
        let (_, middle) = bar_points(&ctx, before, true);
        let after = drag(&mut show, middle);
        let moved = after.min - before.min;
        assert!(moved.x >= 30.0 && moved.y >= 18.0, "dragged by its bar: moved {moved:?}");
        let blank = pos2(after.center().x, after.bottom() - 30.0);
        assert_eq!(drag(&mut show, blank).min, after.min, "dragged by the rest: stays");
    }

    #[test]
    fn macos_bar_leaves_a_window_its_own_size() {
        let settled = |mac: bool, title: &str| {
            let (ctx, mut open) = (egui::Context::default(), true);
            (0..4).map(|_| window_frame_with(&ctx, &mut open, mac, false, title, Vec::new())).last().unwrap()
        };
        assert_eq!(settled(true, "Title").width(), settled(false, "Title").width(), "as wide as with egui's bar");
        let title = "A title much longer than what the window shows";
        let last = settled(true, title);
        let ctx = egui::Context::default();
        ctx.run_ui(RawInput::default(), |_| {}).textures_delta.clear();
        let wide = ctx.fonts_mut(|f| f.layout_no_wrap(title.to_owned(), FontId::proportional(size::TITLE), Color32::WHITE).size().x);
        assert!(last.width() > wide + 2.0 * MAC_DOT_STEP, "room for its title and the dots: {last:?}, title {wide}");
    }

    #[test]
    fn macos_green_dot_maximizes_and_restores() {
        let ctx = egui::Context::default();
        let (mut max, mut open) = (false, true);
        let run = |events: Vec<Event>, max: &mut bool, open: &mut bool| {
            let mut top = egui::Pos2::ZERO;
            ctx.run_ui(RawInput { events, ..Default::default() }, |ui| {
                top = ui.cursor().min;
                bar(ui, "Title", Some(max), Some(open), None, true);
            })
            .textures_delta
            .clear();
            top
        };
        let top = run(Vec::new(), &mut max, &mut open);
        let green = top + egui::vec2(MAC_DOT / 2.0 + 1.0 + MAC_DOT_STEP, (ROW + space::S) / 2.0);
        for expected in [true, false] {
            run(vec![Event::PointerMoved(green), press(green, true)], &mut max, &mut open);
            run(vec![press(green, false)], &mut max, &mut open);
            run(vec![Event::PointerGone], &mut max, &mut open);
            assert_eq!(max, expected);
        }
        assert!(open);
    }

    fn frame(ctx: &egui::Context, v: &mut f64, events: Vec<Event>, modifiers: Modifiers) -> egui::Rect {
        frame_cursor(ctx, v, events, modifiers).0
    }

    fn frame_cursor(ctx: &egui::Context, v: &mut f64, mut events: Vec<Event>, modifiers: Modifiers) -> (egui::Rect, egui::CursorIcon) {
        let mut rect = egui::Rect::NOTHING;
        events.insert(0, Event::ModifiersChanged(modifiers));
        let input = RawInput { events, screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            rect = ui.add(Number::new(v).range(0.0..=3.0).step(0.5).suffix(" m")).rect;
        });
        out.textures_delta.clear();
        (rect, out.platform_output.cursor_icon)
    }

    fn click(ctx: &egui::Context, v: &mut f64, at: egui::Pos2, modifiers: Modifiers) {
        let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers };
        frame(ctx, v, vec![Event::PointerMoved(at), button(true)], modifiers);
        frame(ctx, v, vec![button(false)], modifiers);
        frame(ctx, v, vec![Event::PointerGone], Modifiers::NONE);
    }

    #[test]
    fn the_arrows_step_the_number() {
        let ctx = egui::Context::default();
        let mut v = 1.0;
        let r = frame(&ctx, &mut v, Vec::new(), Modifiers::NONE);
        let (less, more) = (pos2(r.left() + 4.0, r.center().y), pos2(r.right() - 4.0, r.center().y));
        click(&ctx, &mut v, more, Modifiers::NONE);
        assert_eq!(v, 1.5);
        click(&ctx, &mut v, less, Modifiers::NONE);
        click(&ctx, &mut v, less, Modifiers::NONE);
        assert_eq!(v, 0.5);
        click(&ctx, &mut v, more, Modifiers::SHIFT);
        assert_eq!(v, 3.0);
        click(&ctx, &mut v, more, Modifiers::NONE);
        assert_eq!(v, 3.0);
    }

    #[test]
    fn only_the_middle_drags() {
        let ctx = egui::Context::default();
        let mut v = 1.0;
        let r = frame(&ctx, &mut v, Vec::new(), Modifiers::NONE);
        let less = pos2(r.left() + 4.0, r.center().y);
        frame(&ctx, &mut v, vec![Event::PointerMoved(less)], Modifiers::NONE);
        assert_eq!(frame_cursor(&ctx, &mut v, Vec::new(), Modifiers::NONE).1, egui::CursorIcon::Default);
        frame(&ctx, &mut v, vec![Event::PointerMoved(r.center())], Modifiers::NONE);
        assert_ne!(frame_cursor(&ctx, &mut v, Vec::new(), Modifiers::NONE).1, egui::CursorIcon::Default);
        let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        frame(&ctx, &mut v, vec![Event::PointerMoved(less), button(less, true)], Modifiers::NONE);
        let far = pos2(less.x + 60.0, less.y);
        frame(&ctx, &mut v, vec![Event::PointerMoved(far)], Modifiers::NONE);
        frame(&ctx, &mut v, vec![button(far, false)], Modifiers::NONE);
        assert_eq!(v, 0.5);
    }
}
