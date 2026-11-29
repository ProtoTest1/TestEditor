//! Main application: panels, toolbar, mode & format switching, file I/O.

use std::path::PathBuf;

use eframe::egui::{self, Color32, Key, RichText, ScrollArea};

use crate::dialogs::{DialogKind, FileDialog, Outcome};
use crate::editor::{EditAction, Wysiwyg};
use crate::model::{Doc, Format};
use crate::theme::{self, Palette};
use crate::{adoc, md, org, pdf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Wysiwyg,
    Raw,
}

pub struct App {
    doc: Doc,
    fmt: Format,
    mode: Mode,
    dark: bool,
    raw: String,
    editor: Wysiwyg,
    path: Option<PathBuf>,
    dirty: bool,
    actions: Vec<EditAction>,
    dialog: Option<FileDialog>,
    status: Option<(String, bool)>,
    status_at: f64,
    link_url: String,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        Self {
            doc: sample_doc(),
            fmt: Format::Markdown,
            mode: Mode::Wysiwyg,
            dark: true,
            raw: String::new(),
            editor: Wysiwyg::default(),
            path: None,
            dirty: false,
            actions: Vec::new(),
            dialog: None,
            status: None,
            status_at: 0.0,
            link_url: "https://".to_string(),
        }
    }

    fn palette(&self) -> Palette {
        if self.dark {
            Palette::dark()
        } else {
            Palette::light()
        }
    }

    fn serialize(&self) -> String {
        match self.fmt {
            Format::Markdown => md::serialize(&self.doc),
            Format::Org => org::serialize(&self.doc),
            Format::AsciiDoc => adoc::serialize(&self.doc),
        }
    }

    fn parse(&self, src: &str) -> Doc {
        match self.fmt {
            Format::Markdown => md::parse(src),
            Format::Org => org::parse(src),
            Format::AsciiDoc => adoc::parse(src),
        }
    }

    fn set_mode(&mut self, mode: Mode) {
        if mode == self.mode {
            return;
        }
        match mode {
            Mode::Raw => {
                self.editor.unfocus();
                self.raw = self.serialize();
            }
            Mode::Wysiwyg => {
                self.doc = self.parse(&self.raw);
            }
        }
        self.mode = mode;
    }

    fn set_format(&mut self, fmt: Format) {
        if fmt == self.fmt {
            return;
        }
        if self.mode == Mode::Raw {
            self.doc = self.parse(&self.raw);
        }
        self.fmt = fmt;
        self.editor.unfocus();
        if self.mode == Mode::Raw {
            self.raw = self.serialize();
        }
        self.notify(format!("Format : {}", fmt.label()), false);
    }

    fn new_doc(&mut self) {
        self.doc = Doc {
            blocks: vec![crate::model::Block::Paragraph(vec![])],
        };
        self.editor.unfocus();
        self.raw.clear();
        self.path = None;
        self.dirty = false;
        self.notify("Nouveau document".to_string(), false);
    }

    fn sync_doc_from_raw(&mut self) {
        if self.mode == Mode::Raw {
            self.doc = self.parse(&self.raw);
        }
    }

    fn current_content(&mut self) -> String {
        self.sync_doc_from_raw();
        self.serialize()
    }

    fn save(&mut self) {
        if let Some(path) = self.path.clone() {
            let content = self.current_content();
            match std::fs::write(&path, content) {
                Ok(()) => {
                    self.dirty = false;
                    self.notify(
                        format!("Enregistré : {}", path.display()),
                        false,
                    );
                }
                Err(e) => self.notify(format!("Erreur : {e}"), true),
            }
        } else {
            self.open_dialog(DialogKind::Save);
        }
    }

    fn open_dialog(&mut self, kind: DialogKind) {
        self.editor.unfocus();
        let start = self
            .path
            .as_ref()
            .and_then(|p| p.parent())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let filename = match kind {
            DialogKind::ExportPdf => self
                .path
                .as_ref()
                .map(|p| {
                    p.file_stem()
                        .map(|s| format!("{}.pdf", s.to_string_lossy()))
                        .unwrap_or_else(|| "document.pdf".to_string())
                })
                .unwrap_or_else(|| "document.pdf".to_string()),
            DialogKind::Save => self
                .path
                .as_ref()
                .map(|p| {
                    p.file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default()
                })
                .unwrap_or_default(),
            DialogKind::Open => String::new(),
        };
        self.dialog = Some(FileDialog::new(kind, start, filename));
    }

    fn open_path(&mut self, path: PathBuf) {
        match std::fs::read_to_string(&path) {
            Ok(content) => {
                self.fmt = Format::from_path(&path);
                self.doc = match self.fmt {
                    Format::Markdown => md::parse(&content),
                    Format::Org => org::parse(&content),
                    Format::AsciiDoc => adoc::parse(&content),
                };
                self.mode = Mode::Wysiwyg;
                self.editor.unfocus();
                self.raw = content;
                self.path = Some(path);
                self.dirty = false;
                self.notify("Document ouvert".to_string(), false);
            }
            Err(e) => self.notify(format!("Erreur : {e}"), true),
        }
    }

    fn save_path(&mut self, path: PathBuf) {
        let content = self.current_content();
        match std::fs::write(&path, &content) {
            Ok(()) => {
                self.fmt = Format::from_path(&path);
                self.path = Some(path);
                self.dirty = false;
                if self.mode == Mode::Raw {
                    self.raw = content;
                }
                self.notify("Document enregistré".to_string(), false);
            }
            Err(e) => self.notify(format!("Erreur : {e}"), true),
        }
    }

    fn export_pdf(&mut self, path: PathBuf) {
        self.sync_doc_from_raw();
        let title = self
            .path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Document".to_string());
        match pdf::export(&self.doc, &title, &path) {
            Ok(()) => self.notify(format!("PDF exporté : {}", path.display()), false),
            Err(e) => self.notify(e, true),
        }
    }

    fn notify(&mut self, message: String, is_error: bool) {
        self.status = Some((message, is_error));
        self.status_at = -1.0;
    }

    fn mark_status_time(&mut self, now: f64) {
        if self.status_at < 0.0 {
            self.status_at = now;
        }
        if let Some((_, _)) = &self.status
            && now - self.status_at > 4.0 {
                self.status = None;
            }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        theme::apply(&ctx, self.dark);
        self.mark_status_time(ctx.time());

        let mut do_save = false;
        let mut do_open = false;
        let mut do_new = false;
        ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            if ctrl && i.key_pressed(Key::S) {
                do_save = true;
            }
            if ctrl && i.key_pressed(Key::O) {
                do_open = true;
            }
            if ctrl && i.key_pressed(Key::N) {
                do_new = true;
            }
        });
        if do_new {
            self.new_doc();
        }
        if do_open {
            self.open_dialog(DialogKind::Open);
        }
        if do_save {
            self.save();
        }

        let p = self.palette();

        self.top_panel(ui, &p);
        if self.mode == Mode::Wysiwyg {
            self.toolbar_panel(ui, &p);
        }
        self.central_panel(ui, &p);
        self.status_bar(ui, &p);

        if let Some(dialog) = &mut self.dialog {
            let outcome = dialog.show(&ctx, &p);
            if let Some(outcome) = outcome {
                let kind = dialog.kind;
                self.dialog = None;
                match outcome {
                    Outcome::Cancel => {}
                    Outcome::Confirmed(path) => match kind {
                        DialogKind::Open => self.open_path(path),
                        DialogKind::Save => self.save_path(path),
                        DialogKind::ExportPdf => self.export_pdf(path),
                    },
                }
            }
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

impl App {
    fn top_panel(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let mut fmt_selected = self.fmt;
        egui::Panel::top("topbar")
            .frame(
                egui::Frame::new()
                    .fill(p.surface)
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("RustDoc")
                            .strong()
                            .size(17.0)
                            .color(p.primary),
                    );

                    ui.separator();

                    ui.menu_button("Fichier", |ui| {
                        if ui.button("Nouveau    Ctrl+N").clicked() {
                            ui.close();
                            self.new_doc();
                        }
                        if ui.button("Ouvrir…    Ctrl+O").clicked() {
                            ui.close();
                            self.open_dialog(DialogKind::Open);
                        }
                        if ui.button("Enregistrer    Ctrl+S").clicked() {
                            ui.close();
                            self.save();
                        }
                        if ui.button("Enregistrer sous…").clicked() {
                            ui.close();
                            self.open_dialog(DialogKind::Save);
                        }
                        ui.separator();
                        if ui.button("Exporter en PDF…").clicked() {
                            ui.close();
                            self.open_dialog(DialogKind::ExportPdf);
                        }
                        ui.separator();
                        if ui.button("Quitter").clicked() {
                            ui.close();
                            std::process::exit(0);
                        }
                    });

                    egui::ComboBox::from_id_salt("format_combo")
                        .selected_text(RichText::new(self.fmt.label()).color(p.on_surface))
                        .width(110.0)
                        .show_ui(ui, |ui| {
                            let formats = [Format::Markdown, Format::Org, Format::AsciiDoc];
                            for f in formats {
                                ui.selectable_value(&mut fmt_selected, f, f.label());
                            }
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(if self.dark { "☀ Clair" } else { "🌙 Sombre" })
                            .clicked()
                        {
                            self.dark = !self.dark;
                        }

                        if theme::material_button(ui, p, self.mode == Mode::Wysiwyg, "WYSIWYG")
                            .clicked()
                        {
                            self.set_mode(Mode::Wysiwyg);
                        }
                        if theme::material_button(ui, p, self.mode == Mode::Raw, "Brut").clicked()
                        {
                            self.set_mode(Mode::Raw);
                        }
                    });
                });
            });

        if fmt_selected != self.fmt {
            self.set_format(fmt_selected);
        }
    }

    fn toolbar_panel(&mut self, ui: &mut egui::Ui, p: &Palette) {
        egui::Panel::top("toolbar")
            .frame(
                egui::Frame::new()
                    .fill(p.surface_container)
                    .inner_margin(egui::Margin::symmetric(12, 6)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if tool_button(ui, p, "G").on_hover_text("Gras (Ctrl+B)").clicked() {
                        self.actions.push(EditAction::Bold);
                    }
                    if tool_button(ui, p, "I").on_hover_text("Italique (Ctrl+I)").clicked() {
                        self.actions.push(EditAction::Italic);
                    }
                    if tool_button(ui, p, "</>").on_hover_text("Code (Ctrl+E)").clicked() {
                        self.actions.push(EditAction::Code);
                    }
                    if tool_button(ui, p, "🔗").on_hover_text("Lien").clicked() {
                        let url = self.link_url.clone();
                        self.actions.push(EditAction::Link(url));
                    }
                    ui.separator();
                    if tool_button(ui, p, "H1").clicked() {
                        self.actions.push(EditAction::Heading(1));
                    }
                    if tool_button(ui, p, "H2").clicked() {
                        self.actions.push(EditAction::Heading(2));
                    }
                    if tool_button(ui, p, "H3").clicked() {
                        self.actions.push(EditAction::Heading(3));
                    }
                    ui.separator();
                    if tool_button(ui, p, "• Liste").clicked() {
                        self.actions.push(EditAction::ToBulletList);
                    }
                    if tool_button(ui, p, "1. Liste").clicked() {
                        self.actions.push(EditAction::ToOrderedList);
                    }
                    if tool_button(ui, p, "❝ Citation").clicked() {
                        self.actions.push(EditAction::ToQuote);
                    }
                    if tool_button(ui, p, "Bloc code").clicked() {
                        self.actions.push(EditAction::ToCodeBlock);
                    }
                    if tool_button(ui, p, "― Ligne").clicked() {
                        self.actions.push(EditAction::InsertRule);
                    }
                });
            });
    }

    fn central_panel(&mut self, ui: &mut egui::Ui, p: &Palette) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg))
            .show(ui, |ui| match self.mode {
                Mode::Wysiwyg => {
                    let actions = std::mem::take(&mut self.actions);
                    self.editor
                        .show(ui, &mut self.doc, self.fmt, p, &actions, &mut self.dirty);
                }
                Mode::Raw => {
                    self.actions.clear();
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            egui::Frame::new()
                                .inner_margin(egui::Margin::symmetric(16, 12))
                                .show(ui, |ui| {
                                    let resp = ui.add(
                                        egui::TextEdit::multiline(&mut self.raw)
                                            .desired_width(ui.available_width())
                                            .font(egui::TextStyle::Name("code_edit".into())),
                                    );
                                    if resp.changed() {
                                        self.dirty = true;
                                    }
                                });
                        });
                }
            });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        egui::Panel::bottom("statusbar")
            .frame(
                egui::Frame::new()
                    .fill(p.surface)
                    .inner_margin(egui::Margin::symmetric(12, 6)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let file_label = self
                        .path
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "Nouveau document".to_string());
                    ui.label(
                        RichText::new(file_label)
                            .small()
                            .color(p.on_surface_variant),
                    );
                    if self.dirty {
                        ui.label(RichText::new("●").small().color(p.primary));
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let words = if self.mode == Mode::Raw {
                            self.raw.split_whitespace().count()
                        } else {
                            self.doc.word_count()
                        };
                        ui.label(
                            RichText::new(format!("{words} mots"))
                                .small()
                                .color(p.on_surface_variant),
                        );
                        ui.label(
                            RichText::new(self.fmt.label())
                                .small()
                                .color(p.on_surface_variant),
                        );
                    });
                });

                if let Some((message, is_error)) = &self.status {
                    let color = if *is_error { p.error } else { p.success };
                    egui::Area::new(egui::Id::unique("toast"))
                        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -40.0])
                        .order(egui::Order::Foreground)
                        .show(ui, |ui| {
                            egui::Frame::new()
                                .fill(p.surface_container_high)
                                .corner_radius(egui::CornerRadius::same(10))
                                .inner_margin(egui::Margin::symmetric(14, 8))
                                .shadow(egui::epaint::Shadow::NONE)
                                .show(ui, |ui| {
                                    ui.label(RichText::new(message.clone()).color(color));
                                });
                        });
                }
            });
    }
}

fn tool_button(ui: &mut egui::Ui, p: &Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(p.on_surface).size(13.5))
            .fill(Color32::TRANSPARENT)
            .min_size(egui::vec2(0.0, 28.0)),
    )
}

fn sample_doc() -> Doc {
    let md_src = "# Bienvenue dans RustDoc\n\nUn éditeur *WYSIWYG* pour **Markdown**, **Org** et **AsciiDoc**, écrit en `Rust` avec egui.\n\n## Fonctionnalités\n\n- Édition WYSIWYG et mode brut\n- Markdown, Org-mode et AsciiDoc\n- Mode sombre Material 3\n- Export PDF\n- Liaison hypertexte : [site Rust](https://www.rust-lang.org)\n\n> Astuce : cliquez sur un bloc pour l'éditer, Entrée crée un nouveau paragraphe.\n\n1. Ouvrez ou créez un document\n2. Éditez en WYSIWYG ou en brut\n3. Exportez en PDF\n\n```rust\nfn main() {\n    println!(\"Bonjour !\");\n}\n```\n";
    md::parse(md_src)
}
