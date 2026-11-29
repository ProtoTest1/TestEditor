//! WYSIWYG block editor widget for egui.

use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontId, Key, Margin, Sense, Stroke, TextStyle, Vec2,
};
use eframe::egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use eframe::egui::widgets::text_edit::TextEditState;

use crate::fonts;
use crate::inline::{self, SpanKind};
use crate::model::{spans_plain_text, Block, Doc, Format, Span};
use crate::theme::Palette;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Focus {
    pub block: usize,
    pub item: usize,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub enum EditAction {
    Bold,
    Italic,
    Code,
    Link(String),
    Heading(u8),
    ToBulletList,
    ToOrderedList,
    ToQuote,
    ToCodeBlock,
    InsertRule,
    ClearFocus,
}

#[derive(Default)]
pub struct Wysiwyg {
    pub focus: Option<Focus>,
    loaded_for: Option<(Focus, Format)>,
    buf: String,
    sel: (usize, usize),
}

enum Op {
    NewBlockAfter { block: usize, item: usize },
    Delete { block: usize, item: usize },
}

impl Wysiwyg {
    pub fn unfocus(&mut self) {
        self.focus = None;
        self.loaded_for = None;
    }

    fn focus_spans_mut<'a>(&self, doc: &'a mut Doc) -> Option<&'a mut Vec<Span>> {
        let f = self.focus?;
        let block = doc.blocks.get_mut(f.block)?;
        match block {
            Block::Paragraph(spans) | Block::Quote(spans) if f.item == 0 => Some(spans),
            Block::Heading { spans, .. } if f.item == 0 => Some(spans),
            Block::List { items, .. } => items.get_mut(f.item),
            _ => None,
        }
    }

    fn write_back(&self, doc: &mut Doc, fmt: Format) {
        let spans = inline::parse_inline(fmt, &self.buf);
        if let Some(target) = self.focus_spans_mut(doc) {
            *target = spans;
        }
    }

    fn load_focus(&mut self, doc: &Doc, fmt: Format) {
        if let Some(f) = self.focus {
            if self.loaded_for != Some((f, fmt)) {
                self.buf = doc
                    .blocks
                    .get(f.block)
                    .map(|b| match b {
                        Block::Paragraph(spans) | Block::Quote(spans) if f.item == 0 => {
                            inline::serialize_inline(fmt, spans)
                        }
                        Block::Heading { spans, .. } if f.item == 0 => {
                            inline::serialize_inline(fmt, spans)
                        }
                        Block::List { items, .. } => items
                            .get(f.item)
                            .map(|s| inline::serialize_inline(fmt, s))
                            .unwrap_or_default(),
                        _ => String::new(),
                    })
                    .unwrap_or_default();
                let end = self.buf.chars().count();
                self.sel = (end, end);
                self.loaded_for = Some((f, fmt));
            }
        } else {
            self.loaded_for = None;
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut Doc,
        fmt: Format,
        p: &Palette,
        actions: &[EditAction],
        dirty: &mut bool,
    ) {
        if doc.blocks.is_empty() {
            doc.blocks.push(Block::Paragraph(vec![]));
        }

        self.apply_actions(doc, fmt, actions, dirty);

        if ui.input(|i| i.key_pressed(Key::Escape)) && self.focus.is_some() {
            self.write_back(doc, fmt);
            self.focus = None;
            self.loaded_for = None;
        }

        self.load_focus(doc, fmt);

        let mut ops: Vec<Op> = Vec::new();

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin(Margin::symmetric(28, 20))
                    .show(ui, |ui| {
                        for bi in 0..doc.blocks.len() {
                            self.render_block(ui, doc, fmt, p, bi, &mut ops, dirty);
                        }

                        let (_, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 160.0),
                            Sense::click(),
                        );
                        if resp.clicked() {
                            let last = doc.blocks.len().saturating_sub(1);
                            self.focus = Some(Focus { block: last, item: 0 });
                            *dirty = true;
                        }
                    });
            });

        for op in ops {
            match op {
                Op::NewBlockAfter { block, item } => self.insert_after(doc, block, item),
                Op::Delete { block, item } => self.delete(doc, block, item),
            }
        }
    }

    fn insert_after(&mut self, doc: &mut Doc, block: usize, item: usize) {
        let new_focus = match doc.blocks.get_mut(block) {
            Some(Block::List { items, .. }) => {
                items.insert(item + 1, vec![]);
                Some(Focus { block, item: item + 1 })
            }
            Some(_) => {
                doc.blocks.insert(block + 1, Block::Paragraph(vec![]));
                Some(Focus { block: block + 1, item: 0 })
            }
            None => None,
        };
        self.focus = new_focus;
        self.loaded_for = None;
    }

    fn delete(&mut self, doc: &mut Doc, block: usize, item: usize) {
        let new_focus = match doc.blocks.get_mut(block) {
            Some(Block::List { items, .. }) => {
                if items.len() > 1 {
                    items.remove(item);
                    Some(Focus {
                        block,
                        item: item.saturating_sub(1),
                    })
                } else {
                    doc.blocks.remove(block);
                    Some(Focus {
                        block: block.saturating_sub(1),
                        item: 0,
                    })
                }
            }
            _ => {
                doc.blocks.remove(block);
                if doc.blocks.is_empty() {
                    doc.blocks.push(Block::Paragraph(vec![]));
                    None
                } else {
                    Some(Focus {
                        block: block.saturating_sub(1),
                        item: 0,
                    })
                }
            }
        };
        self.focus = new_focus;
        self.loaded_for = None;
    }

    fn apply_actions(
        &mut self,
        doc: &mut Doc,
        fmt: Format,
        actions: &[EditAction],
        dirty: &mut bool,
    ) {
        for action in actions {
            match action {
                EditAction::Bold => self.wrap(fmt, doc, SpanKind::Bold, "", dirty),
                EditAction::Italic => self.wrap(fmt, doc, SpanKind::Italic, "", dirty),
                EditAction::Code => self.wrap(fmt, doc, SpanKind::Code, "", dirty),
                EditAction::Link(url) => self.wrap(fmt, doc, SpanKind::Link, url, dirty),
                EditAction::Heading(level) => {
                    let spans = self.current_spans(doc, fmt);
                    let idx = self
                        .focus
                        .map(|x| x.block)
                        .unwrap_or(doc.blocks.len().saturating_sub(1));
                    if idx < doc.blocks.len() {
                        doc.blocks[idx] = Block::Heading { level: *level, spans };
                        self.focus = Some(Focus { block: idx, item: 0 });
                        self.loaded_for = None;
                    }
                    *dirty = true;
                }
                EditAction::ToBulletList => self.convert_to_list(doc, fmt, false, dirty),
                EditAction::ToOrderedList => self.convert_to_list(doc, fmt, true, dirty),
                EditAction::ToQuote => {
                    let spans = self.current_spans(doc, fmt);
                    let idx = self
                        .focus
                        .map(|x| x.block)
                        .unwrap_or(doc.blocks.len().saturating_sub(1));
                    if idx < doc.blocks.len() {
                        doc.blocks[idx] = Block::Quote(spans);
                        self.focus = Some(Focus { block: idx, item: 0 });
                        self.loaded_for = None;
                    }
                    *dirty = true;
                }
                EditAction::ToCodeBlock => {
                    let spans = self.current_spans(doc, fmt);
                    let idx = self
                        .focus
                        .map(|x| x.block)
                        .unwrap_or(doc.blocks.len().saturating_sub(1));
                    if idx < doc.blocks.len() {
                        doc.blocks[idx] = Block::Code {
                            lang: String::new(),
                            text: spans_plain_text(&spans),
                        };
                        self.focus = None;
                        self.loaded_for = None;
                    }
                    *dirty = true;
                }
                EditAction::InsertRule => {
                    let idx = self.focus.map(|x| x.block + 1).unwrap_or(doc.blocks.len());
                    doc.blocks.insert(idx, Block::Rule);
                    *dirty = true;
                }
                EditAction::ClearFocus => {
                    if self.focus.is_some() {
                        self.write_back(doc, fmt);
                    }
                    self.focus = None;
                    self.loaded_for = None;
                }
            }
        }
    }

    fn current_spans(&self, doc: &Doc, fmt: Format) -> Vec<Span> {
        if self.focus.is_some() {
            return inline::parse_inline(fmt, &self.buf);
        }
        let idx = doc.blocks.len().saturating_sub(1);
        match doc.blocks.get(idx) {
            Some(Block::Paragraph(spans)) | Some(Block::Quote(spans)) => spans.clone(),
            Some(Block::Heading { spans, .. }) => spans.clone(),
            Some(Block::List { items, .. }) => items.first().cloned().unwrap_or_default(),
            Some(Block::Code { text, .. }) => vec![Span::Text(text.clone())],
            _ => vec![],
        }
    }

    fn convert_to_list(&mut self, doc: &mut Doc, fmt: Format, ordered: bool, dirty: &mut bool) {
        let spans = self.current_spans(doc, fmt);
        let idx = self
            .focus
            .map(|x| x.block)
            .unwrap_or(doc.blocks.len().saturating_sub(1));
        if idx < doc.blocks.len() {
            doc.blocks[idx] = Block::List {
                ordered,
                items: vec![spans],
            };
            self.focus = Some(Focus { block: idx, item: 0 });
            self.loaded_for = None;
        }
        *dirty = true;
    }

    fn wrap(&mut self, fmt: Format, doc: &mut Doc, kind: SpanKind, url: &str, dirty: &mut bool) {
        if self.focus.is_none() {
            return;
        }
        let (new_buf, new_sel) = inline::wrap_selection(fmt, &self.buf, self.sel, kind, url);
        self.buf = new_buf;
        self.sel = new_sel;
        self.write_back(doc, fmt);
        *dirty = true;
    }

    #[allow(clippy::too_many_arguments)]
    fn render_block(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut Doc,
        fmt: Format,
        p: &Palette,
        bi: usize,
        ops: &mut Vec<Op>,
        dirty: &mut bool,
    ) {
        let block_focused = self.focus.map(|f| f.block) == Some(bi);
        let item_focused = block_focused && self.focus.map(|f| f.item) == Some(0);

        let kind = doc.blocks.get(bi).map(std::mem::discriminant);
        let Some(kind) = kind else { return };

        match kind {
            k if k == std::mem::discriminant(&Block::Heading { level: 1, spans: vec![] }) => {
                if item_focused {
                    let resp = self.render_text_edit(ui, bi, 0, "h1");
                    self.handle_edit_response(ui, resp, fmt, doc, bi, 0, ops, dirty);
                } else {
                    let (level, spans) = match doc.blocks.get(bi) {
                        Some(Block::Heading { level, spans }) => (*level, spans.clone()),
                        _ => return,
                    };
                    let job = spans_to_job(&spans, heading_size(level), p.on_surface, p, true, false, false);
                    self.render_galley(ui, p, job, bi, 0, 6.0);
                }
            }
            k if k == std::mem::discriminant(&Block::Paragraph(vec![])) => {
                if item_focused {
                    let resp = self.render_text_edit(ui, bi, 0, "body_edit");
                    self.handle_edit_response(ui, resp, fmt, doc, bi, 0, ops, dirty);
                } else {
                    let spans = match doc.blocks.get(bi) {
                        Some(Block::Paragraph(spans)) => spans.clone(),
                        _ => return,
                    };
                    let job = spans_to_job(&spans, 16.0, p.on_surface, p, false, false, false);
                    self.render_galley(ui, p, job, bi, 0, 4.0);
                }
            }
            k if k == std::mem::discriminant(&Block::Quote(vec![])) => {
                if item_focused {
                    let mut resp = None;
                    ui.horizontal(|ui| {
                        paint_quote_bar(ui, p);
                        resp = Some(self.render_text_edit(ui, bi, 0, "body_edit"));
                    });
                    if let Some(resp) = resp {
                        self.handle_edit_response(ui, resp, fmt, doc, bi, 0, ops, dirty);
                    }
                } else {
                    let spans = match doc.blocks.get(bi) {
                        Some(Block::Quote(spans)) => spans.clone(),
                        _ => return,
                    };
                    let job = spans_to_job(&spans, 16.0, p.on_surface_variant, p, false, true, false);
                    let mut clicked = false;
                    ui.horizontal(|ui| {
                        paint_quote_bar(ui, p);
                        clicked = self.render_galley_inner(ui, p, job, 4.0);
                    });
                    if clicked {
                        self.focus = Some(Focus { block: bi, item: 0 });
                        self.loaded_for = None;
                    }
                }
            }
            k if k == std::mem::discriminant(&Block::Code { lang: String::new(), text: String::new() }) => {
                let Some(Block::Code { lang, text }) = doc.blocks.get_mut(bi) else { return };
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("langage")
                            .small()
                            .color(p.on_surface_variant),
                    );
                    if ui
                        .add(
                            egui::TextEdit::singleline(lang)
                                .desired_width(120.0)
                                .font(TextStyle::Monospace),
                        )
                        .changed()
                    {
                        *dirty = true;
                    }
                });
                let resp = egui::Frame::new()
                    .fill(p.code_bg)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(text)
                                .desired_width(ui.available_width())
                                .font(TextStyle::Name("code_edit".into())),
                        )
                    })
                    .inner;
                if resp.changed() {
                    *dirty = true;
                }
            }
            k if k == std::mem::discriminant(&Block::List { ordered: false, items: vec![] }) => {
                let (ordered, item_count) = match doc.blocks.get(bi) {
                    Some(Block::List { ordered, items }) => (*ordered, items.len()),
                    _ => return,
                };
                for ii in 0..item_count {
                    let this_item_focused = block_focused && self.focus.map(|f| f.item) == Some(ii);
                    let marker = if ordered {
                        format!("{}.", ii + 1)
                    } else {
                        "•".to_string()
                    };

                    let mut entered = false;
                    let mut deleted = false;
                    let mut edited = false;
                    let mut clicked = false;
                    let mut had_focus = false;

                    ui.horizontal(|ui| {
                        ui.add_space(10.0);
                        ui.label(egui::RichText::new(&marker).color(p.primary).size(16.0));
                        if this_item_focused {
                            let resp = self.render_text_edit(ui, bi, 0, "body_edit");
                            edited = resp.changed();
                            had_focus = resp.has_focus();
                        } else {
                            let spans = doc
                                .blocks
                                .get(bi)
                                .and_then(|b| match b {
                                    Block::List { items, .. } => items.get(ii).cloned(),
                                    _ => None,
                                })
                                .unwrap_or_default();
                            let job = spans_to_job(&spans, 16.0, p.on_surface, p, false, false, false);
                            clicked = self.render_galley_inner(ui, p, job, 3.0);
                        }
                    });

                    if edited {
                        let spans = inline::parse_inline(fmt, &self.buf);
                        if let Some(Block::List { items, .. }) = doc.blocks.get_mut(bi)
                            && let Some(sp) = items.get_mut(ii) {
                                *sp = spans;
                            }
                        *dirty = true;
                    }
                    if had_focus {
                        self.handle_shortcuts(ui, fmt, doc, dirty);
                        if ui.input(|i| i.key_pressed(Key::Enter)) {
                            entered = true;
                        }
                        if ui.input(|i| i.key_pressed(Key::Backspace)) && self.buf.is_empty() {
                            deleted = true;
                        }
                    }
                    if entered {
                        ops.push(Op::NewBlockAfter { block: bi, item: ii });
                    }
                    if deleted {
                        ops.push(Op::Delete { block: bi, item: ii });
                    }
                    if clicked {
                        self.focus = Some(Focus { block: bi, item: ii });
                        self.loaded_for = None;
                    }
                }
            }
            _ => {
                let width = ui.available_width();
                let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::hover());
                let y = rect.center().y;
                ui.painter().line_segment(
                    [egui::pos2(rect.min.x + 8.0, y), egui::pos2(rect.max.x - 8.0, y)],
                    Stroke::new(1.0, p.outline),
                );
            }
        }

        ui.add_space(4.0);
    }

    fn render_text_edit(
        &mut self,
        ui: &mut egui::Ui,
        bi: usize,
        ii: usize,
        style: &'static str,
    ) -> egui::Response {
        let id = egui::Id::unique(("block_edit", bi, ii));
        let te = egui::TextEdit::singleline(&mut self.buf)
            .id(id)
            .desired_width(ui.available_width() - 8.0)
            .font(TextStyle::Name(style.into()));
        ui.add(te)
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_edit_response(
        &mut self,
        ui: &mut egui::Ui,
        resp: egui::Response,
        fmt: Format,
        doc: &mut Doc,
        bi: usize,
        ii: usize,
        ops: &mut Vec<Op>,
        dirty: &mut bool,
    ) {
        if resp.changed() {
            self.write_back(doc, fmt);
            *dirty = true;
        }

        if let Some(state) = TextEditState::load(ui.ctx(), resp.id)
            && let Some(range) = state.cursor.char_range() {
                let a: usize = range.primary.index.into();
                let b: usize = range.secondary.index.into();
                self.sel = (a.min(b), a.max(b));
            }

        if resp.has_focus() {
            self.handle_shortcuts(ui, fmt, doc, dirty);
            if ui.input(|i| i.key_pressed(Key::Enter)) {
                ops.push(Op::NewBlockAfter { block: bi, item: ii });
            }
            if ui.input(|i| i.key_pressed(Key::Backspace)) && self.buf.is_empty() {
                ops.push(Op::Delete { block: bi, item: ii });
            }
        }
    }

    fn handle_shortcuts(&mut self, ui: &mut egui::Ui, fmt: Format, doc: &mut Doc, dirty: &mut bool) {
        let ctrl = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
        if ctrl && ui.input(|i| i.key_pressed(Key::B)) {
            self.wrap(fmt, doc, SpanKind::Bold, "", dirty);
            self.restore_selection(ui);
        }
        if ctrl && ui.input(|i| i.key_pressed(Key::I)) {
            self.wrap(fmt, doc, SpanKind::Italic, "", dirty);
            self.restore_selection(ui);
        }
        if ctrl && ui.input(|i| i.key_pressed(Key::E)) {
            self.wrap(fmt, doc, SpanKind::Code, "", dirty);
            self.restore_selection(ui);
        }
    }

    fn restore_selection(&self, ui: &mut egui::Ui) {
        if let Some(f) = self.focus {
            let id = egui::Id::unique(("block_edit", f.block, f.item));
            if let Some(mut state) = TextEditState::load(ui.ctx(), id) {
                state.cursor.set_char_range(Some(CCursorRange::two(
                    CCursor::new(self.sel.0),
                    CCursor::new(self.sel.1),
                )));
                state.store(ui.ctx(), id);
            }
        }
    }

    fn render_galley(&mut self, ui: &mut egui::Ui, p: &Palette, job: LayoutJob, bi: usize, ii: usize, pad_y: f32) {
        let clicked = self.render_galley_inner(ui, p, job, pad_y);
        if clicked {
            self.focus = Some(Focus { block: bi, item: ii });
            self.loaded_for = None;
        }
    }

    fn render_galley_inner(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        mut job: LayoutJob,
        pad_y: f32,
    ) -> bool {
        let pad_x = 8.0;
        job.wrap.max_width = ui.available_width() - 2.0 * pad_x;
        let galley = ui.painter().layout_job(job);
        let size = Vec2::new(ui.available_width(), galley.size().y + 2.0 * pad_y);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(6),
                p.surface_container.gamma_multiply(0.6),
            );
            ui.ctx().set_cursor_icon(CursorIcon::Text);
        }
        ui.painter().galley(rect.min + Vec2::new(pad_x, pad_y), galley, p.on_surface);
        resp.clicked()
    }
}

fn heading_size(level: u8) -> f32 {
    match level {
        1 => 26.0,
        2 => 22.0,
        3 => 19.0,
        _ => 17.0,
    }
}

fn paint_quote_bar(ui: &mut egui::Ui, p: &Palette) {
    let height = 22.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(4.0, height), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(2), p.quote_bar);
}

fn spans_to_job(
    spans: &[Span],
    size: f32,
    color: Color32,
    p: &Palette,
    bold: bool,
    italic: bool,
    underline: bool,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    append_spans(&mut job, spans, size, color, p, bold, italic, underline);
    job
}

#[allow(clippy::too_many_arguments)]
fn append_spans(
    job: &mut LayoutJob,
    spans: &[Span],
    size: f32,
    color: Color32,
    p: &Palette,
    bold: bool,
    italic: bool,
    underline: bool,
) {
    let family = fonts::font_family(bold, italic);
    for span in spans {
        match span {
            Span::Text(text) => {
                job.append(
                    text,
                    0.0,
                    TextFormat {
                        font_id: FontId::new(size, family.clone()),
                        color,
                        underline: if underline {
                            Stroke::new(1.0, color)
                        } else {
                            Stroke::NONE
                        },
                        italics: italic && family == egui::FontFamily::Proportional,
                        ..TextFormat::default()
                    },
                );
            }
            Span::Bold(inner) => {
                append_spans(job, inner, size, color, p, true, italic, underline);
            }
            Span::Italic(inner) => {
                append_spans(job, inner, size, color, p, bold, true, underline);
            }
            Span::Underline(inner) => {
                append_spans(job, inner, size, color, p, bold, italic, true);
            }
            Span::Code(text) => {
                job.append(
                    text,
                    0.0,
                    TextFormat {
                        font_id: FontId::monospace(size * 0.9),
                        color,
                        background: p.code_bg,
                        ..TextFormat::default()
                    },
                );
            }
            Span::Link { label, .. } => {
                job.append(
                    label,
                    0.0,
                    TextFormat {
                        font_id: FontId::new(size, family.clone()),
                        color: p.link,
                        underline: Stroke::new(1.0, p.link),
                        ..TextFormat::default()
                    },
                );
            }
        }
    }
}
