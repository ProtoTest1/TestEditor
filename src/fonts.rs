//! Font setup: Roboto (Material) embedded in the binary for UI and PDF export.

use eframe::egui;

pub const REGULAR: &[u8] = include_bytes!("../assets/fonts/Roboto-Regular.ttf");
pub const BOLD: &[u8] = include_bytes!("../assets/fonts/Roboto-Bold.ttf");
pub const ITALIC: &[u8] = include_bytes!("../assets/fonts/Roboto-Italic.ttf");
pub const BOLD_ITALIC: &[u8] = include_bytes!("../assets/fonts/Roboto-BoldItalic.ttf");

pub const FAMILY_BOLD: &str = "roboto-bold";
pub const FAMILY_ITALIC: &str = "roboto-italic";
pub const FAMILY_BOLD_ITALIC: &str = "roboto-bold-italic";

pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    fonts.font_data.insert(
        "roboto-regular".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(REGULAR)),
    );
    fonts.font_data.insert(
        "roboto-bold".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(BOLD)),
    );
    fonts.font_data.insert(
        "roboto-italic".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(ITALIC)),
    );
    fonts.font_data.insert(
        "roboto-bold-italic".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(BOLD_ITALIC)),
    );

    let base = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let mut proportional = vec!["roboto-regular".to_owned()];
    proportional.extend(base.iter().cloned());
    fonts
        .families
        .insert(egui::FontFamily::Proportional, proportional.clone());

    let named = |primary: &str| -> Vec<String> {
        let mut v = vec![primary.to_owned()];
        v.extend(base.iter().cloned());
        v
    };

    fonts.families.insert(
        egui::FontFamily::Name(FAMILY_BOLD.into()),
        named("roboto-bold"),
    );
    fonts.families.insert(
        egui::FontFamily::Name(FAMILY_ITALIC.into()),
        named("roboto-italic"),
    );
    fonts.families.insert(
        egui::FontFamily::Name(FAMILY_BOLD_ITALIC.into()),
        named("roboto-bold-italic"),
    );

    ctx.set_fonts(fonts);
}

pub fn font_family(bold: bool, italic: bool) -> egui::FontFamily {
    match (bold, italic) {
        (true, true) => egui::FontFamily::Name(FAMILY_BOLD_ITALIC.into()),
        (true, false) => egui::FontFamily::Name(FAMILY_BOLD.into()),
        (false, true) => egui::FontFamily::Name(FAMILY_ITALIC.into()),
        (false, false) => egui::FontFamily::Proportional,
    }
}
