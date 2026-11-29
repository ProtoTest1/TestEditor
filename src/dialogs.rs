//! In-app file dialogs (no native dependencies).

use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, CornerRadius, Margin, Order, RichText, ScrollArea, Sense};

use crate::theme::Palette;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DialogKind {
    Open,
    Save,
    ExportPdf,
}

impl DialogKind {
    fn title(self) -> &'static str {
        match self {
            DialogKind::Open => "Ouvrir un fichier",
            DialogKind::Save => "Enregistrer sous",
            DialogKind::ExportPdf => "Exporter en PDF",
        }
    }

    fn confirm_label(self) -> &'static str {
        match self {
            DialogKind::Open => "Ouvrir",
            DialogKind::Save => "Enregistrer",
            DialogKind::ExportPdf => "Exporter",
        }
    }
}

pub enum Outcome {
    Confirmed(PathBuf),
    Cancel,
}

pub struct FileDialog {
    pub kind: DialogKind,
    dir: PathBuf,
    pub filename: String,
    entries: Vec<Entry>,
    need_refresh: bool,
}

struct Entry {
    name: String,
    path: PathBuf,
    is_dir: bool,
}

fn supported(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(ext.as_str(), "md" | "markdown" | "org" | "adoc" | "asciidoc" | "asc" | "txt")
}

impl FileDialog {
    pub fn new(kind: DialogKind, start_dir: PathBuf, filename: String) -> Self {
        let mut dialog = Self {
            kind,
            dir: start_dir,
            filename,
            entries: Vec::new(),
            need_refresh: true,
        };
        dialog.refresh();
        dialog
    }

    fn refresh(&mut self) {
        let mut entries: Vec<Entry> = Vec::new();
        if let Ok(read) = std::fs::read_dir(&self.dir) {
            for item in read.flatten() {
                let path = item.path();
                let name = item
                    .file_name()
                    .to_string_lossy()
                    .to_string();
                if name.starts_with('.') {
                    continue;
                }
                let is_dir = path.is_dir();
                if !is_dir && self.kind == DialogKind::Open && !supported(&path) {
                    continue;
                }
                entries.push(Entry { name, path, is_dir });
            }
        }
        entries.sort_by(|a, b| match (b.is_dir, a.is_dir) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        });
        self.entries = entries;
        self.need_refresh = false;
    }

    pub fn show(&mut self, ctx: &egui::Context, p: &Palette) -> Option<Outcome> {
        let mut outcome: Option<Outcome> = None;

        let dim_id = egui::Id::unique("dialog_dim");
        egui::Area::new(dim_id)
            .order(Order::Middle)
            .fixed_pos(egui::pos2(0.0, 0.0))
            .show(ctx, |ui| {
                let size = ui.available_size();
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                ui.painter()
                    .rect_filled(rect, 0, Color32::from_black_alpha(140));
            });

        let id = egui::Id::unique("dialog_box");
        egui::Area::new(id)
            .order(Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.surface)
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::same(18))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 32,
                        spread: 0,
                        color: Color32::from_black_alpha(90),
                    })
                    .show(ui, |ui| {
                        ui.set_width(520.0);
                        ui.set_height(420.0);

                        ui.label(RichText::new(self.kind.title()).strong().size(18.0));
                        ui.add_space(6.0);

                        ui.horizontal(|ui| {
                            if ui.button("⬆ Dossier parent").clicked()
                                && let Some(parent) = self.dir.parent() {
                                    self.dir = parent.to_path_buf();
                                    self.need_refresh = true;
                                }
                            ui.label(
                                RichText::new(self.dir.display().to_string())
                                    .small()
                                    .color(p.on_surface_variant),
                            );
                        });
                        ui.add_space(4.0);

                        ScrollArea::vertical()
                            .max_height(260.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if self.need_refresh {
                                    self.refresh();
                                }
                                for entry in &self.entries {
                                    let icon = if entry.is_dir { "▸" } else { "≡" };
                                    let text = RichText::new(format!("{icon} {}", entry.name))
                                        .color(if entry.is_dir {
                                            p.primary
                                        } else if supported(&entry.path) {
                                            p.on_surface
                                        } else {
                                            p.on_surface_variant
                                        });
                                    if ui.add(egui::Button::new(text).fill(Color32::TRANSPARENT)).clicked() {
                                        if entry.is_dir {
                                            self.dir = entry.path.clone();
                                            self.need_refresh = true;
                                        } else {
                                            self.filename = entry.name.clone();
                                        }
                                    }
                                }
                                if self.entries.is_empty() {
                                    ui.label(
                                        RichText::new("Dossier vide")
                                            .small()
                                            .color(p.on_surface_variant),
                                    );
                                }
                            });

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label("Nom :");
                            let resp =
                                ui.add(egui::TextEdit::singleline(&mut self.filename).desired_width(300.0));
                            if self.kind == DialogKind::ExportPdf
                                && !self.filename.ends_with(".pdf")
                                && !self.filename.is_empty()
                                && resp.changed()
                            {
                                self.filename.push_str(".pdf");
                            }
                        });

                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if ui.button("Annuler").clicked() {
                                outcome = Some(Outcome::Cancel);
                            }
                            let target = self.dir.join(&self.filename);
                            let confirm = ui.add_enabled(
                                !self.filename.trim().is_empty(),
                                egui::Button::new(
                                    RichText::new(self.kind.confirm_label())
                                        .strong()
                                        .color(p.on_primary),
                                )
                                .fill(p.primary),
                            );
                            if confirm.clicked() {
                                if self.kind == DialogKind::Open {
                                    outcome = Some(Outcome::Confirmed(target));
                                } else if target.exists() && self.kind != DialogKind::ExportPdf {
                                    self.filename.push_str("");
                                    outcome = Some(Outcome::Confirmed(target));
                                } else {
                                    outcome = Some(Outcome::Confirmed(target));
                                }
                            }
                        });
                    });
            });

        outcome
    }
}
