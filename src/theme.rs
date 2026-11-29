//! Material 3 color tokens and egui theme application.

use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub bg: egui::Color32,
    pub surface: egui::Color32,
    pub surface_container: egui::Color32,
    pub surface_container_high: egui::Color32,
    pub on_surface: egui::Color32,
    pub on_surface_variant: egui::Color32,
    pub outline: egui::Color32,
    pub primary: egui::Color32,
    pub on_primary: egui::Color32,
    pub primary_container: egui::Color32,
    pub on_primary_container: egui::Color32,
    pub code_bg: egui::Color32,
    pub link: egui::Color32,
    pub quote_bar: egui::Color32,
    pub error: egui::Color32,
    pub success: egui::Color32,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            bg: egui::Color32::from_rgb(0x13, 0x12, 0x17),
            surface: egui::Color32::from_rgb(0x1D, 0x1B, 0x20),
            surface_container: egui::Color32::from_rgb(0x21, 0x1F, 0x26),
            surface_container_high: egui::Color32::from_rgb(0x2B, 0x29, 0x30),
            on_surface: egui::Color32::from_rgb(0xE6, 0xE0, 0xE9),
            on_surface_variant: egui::Color32::from_rgb(0xCA, 0xC4, 0xD0),
            outline: egui::Color32::from_rgb(0x49, 0x45, 0x4E),
            primary: egui::Color32::from_rgb(0xD0, 0xBC, 0xFF),
            on_primary: egui::Color32::from_rgb(0x38, 0x1E, 0x72),
            primary_container: egui::Color32::from_rgb(0x4F, 0x37, 0x8B),
            on_primary_container: egui::Color32::from_rgb(0xEA, 0xDD, 0xFF),
            code_bg: egui::Color32::from_rgb(0x16, 0x14, 0x1A),
            link: egui::Color32::from_rgb(0xB8, 0xC3, 0xFF),
            quote_bar: egui::Color32::from_rgb(0xD0, 0xBC, 0xFF),
            error: egui::Color32::from_rgb(0xF2, 0xB8, 0xB5),
            success: egui::Color32::from_rgb(0x8F, 0xD4, 0x94),
        }
    }

    pub fn light() -> Self {
        Self {
            bg: egui::Color32::from_rgb(0xFE, 0xF7, 0xFF),
            surface: egui::Color32::from_rgb(0xFF, 0xFF, 0xFF),
            surface_container: egui::Color32::from_rgb(0xF3, 0xED, 0xF7),
            surface_container_high: egui::Color32::from_rgb(0xEC, 0xDF, 0xF3),
            on_surface: egui::Color32::from_rgb(0x1D, 0x1B, 0x20),
            on_surface_variant: egui::Color32::from_rgb(0x49, 0x45, 0x4E),
            outline: egui::Color32::from_rgb(0x79, 0x74, 0x7F),
            primary: egui::Color32::from_rgb(0x67, 0x50, 0xA4),
            on_primary: egui::Color32::from_rgb(0xFF, 0xFF, 0xFF),
            primary_container: egui::Color32::from_rgb(0xEA, 0xDD, 0xFF),
            on_primary_container: egui::Color32::from_rgb(0x21, 0x00, 0x5E),
            code_bg: egui::Color32::from_rgb(0xF1, 0xEC, 0xF4),
            link: egui::Color32::from_rgb(0x41, 0x54, 0xB0),
            quote_bar: egui::Color32::from_rgb(0x67, 0x50, 0xA4),
            error: egui::Color32::from_rgb(0xB3, 0x26, 0x1E),
            success: egui::Color32::from_rgb(0x1B, 0x6B, 0x3A),
        }
    }
}

pub fn apply(ctx: &egui::Context, dark: bool) {
    let p = if dark { Palette::dark() } else { Palette::light() };

    let visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    let mut v = visuals;
    v.panel_fill = p.bg;
    v.window_fill = p.surface;
    v.extreme_bg_color = p.bg;
    v.faint_bg_color = p.surface_container;
    v.selection.bg_fill = p.primary.gamma_multiply(0.35);
    v.selection.stroke = egui::Stroke::new(1.0, p.primary);
    v.override_text_color = Some(p.on_surface);
    v.widgets.noninteractive.bg_fill = p.surface_container;
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, p.on_surface);
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, p.outline);
    v.widgets.inactive.bg_fill = p.surface_container_high;
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, p.on_surface);
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, p.outline);
    v.widgets.hovered.bg_fill = p.surface_container_high;
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.2, p.on_surface);
    v.widgets.active.bg_fill = p.primary.gamma_multiply(0.5);
    v.widgets.active.fg_stroke = egui::Stroke::new(1.5, p.on_surface);
    v.widgets.open.bg_fill = p.surface_container_high;
    v.window_corner_radius = egui::CornerRadius::same(16);
    v.menu_corner_radius = egui::CornerRadius::same(12);
    ctx.set_visuals(v);

    let mut style_set = |style: &mut egui::Style| {
    style.text_styles = [
        (egui::TextStyle::Body, egui::FontId::proportional(15.0)),
        (egui::TextStyle::Button, egui::FontId::proportional(14.0)),
        (egui::TextStyle::Small, egui::FontId::proportional(11.0)),
        (egui::TextStyle::Heading, egui::FontId::proportional(20.0)),
        (egui::TextStyle::Monospace, egui::FontId::monospace(13.0)),
        (egui::TextStyle::Name("h1".into()), egui::FontId::proportional(26.0)),
        (egui::TextStyle::Name("h2".into()), egui::FontId::proportional(22.0)),
        (egui::TextStyle::Name("h3".into()), egui::FontId::proportional(19.0)),
        (egui::TextStyle::Name("h4".into()), egui::FontId::proportional(17.0)),
        (egui::TextStyle::Name("body_edit".into()), egui::FontId::proportional(16.0)),
        (egui::TextStyle::Name("code_edit".into()), egui::FontId::monospace(14.0)),
    ]
    .into();
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
        style.spacing.menu_margin = egui::Margin::same(6);
    };
    ctx.all_styles_mut(&mut style_set);
}

/// Material-ish button: filled when `active`, tonal otherwise.
pub fn material_button(ui: &mut egui::Ui, p: &Palette, active: bool, label: &str) -> egui::Response {
    let button = if active {
        egui::Button::new(
            egui::RichText::new(label)
                .color(p.on_primary)
                .strong(),
        )
        .fill(p.primary)
        .min_size(egui::vec2(0.0, 30.0))
    } else {
        egui::Button::new(egui::RichText::new(label).color(p.on_surface_variant))
            .fill(egui::Color32::TRANSPARENT)
            .min_size(egui::vec2(0.0, 30.0))
    };
    ui.add(button)
}
