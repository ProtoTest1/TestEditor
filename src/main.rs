//! RustDoc — éditeur WYSIWYG Markdown / Org / AsciiDoc en Rust pur (egui).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adoc;
mod app;
mod dialogs;
mod editor;
mod fonts;
mod inline;
mod md;
mod model;
mod org;
mod pdf;
mod theme;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([720.0, 480.0]),
        ..Default::default()
    };

    eframe::run_native(
        "RustDoc — Éditeur WYSIWYG",
        options,
        Box::new(|cc| {
            fonts::install(&cc.egui_ctx);
            Ok(Box::new(app::App::new()))
        }),
    )
}
