//! PDF export built on genpdf, reusing the fonts embedded for the UI.

use std::path::Path;

use genpdf::elements::{Break, LinearLayout, OrderedList, Paragraph, PaddedElement, UnorderedList};
use genpdf::fonts::{FontData, FontFamily};
use genpdf::style::{Color, Style};
use genpdf::{Document, Margins, PaperSize};

use crate::model::{Block, Doc, Span};

fn load_font(bytes: &[u8], label: &str) -> Result<FontData, String> {
    FontData::new(bytes.to_vec(), None).map_err(|e| format!("{label}: {e}"))
}

fn mono_bytes() -> Result<Vec<u8>, String> {
    let defs = eframe::egui::FontDefinitions::default();
    defs.font_data
        .get("Hack")
        .map(|fd| fd.font.as_ref().as_ref().to_vec())
        .ok_or_else(|| "police monospace introuvable".to_string())
}

pub fn export(doc: &Doc, title: &str, path: &Path) -> Result<(), String> {
    let family = FontFamily {
        regular: load_font(crate::fonts::REGULAR, "regular")?,
        bold: load_font(crate::fonts::BOLD, "bold")?,
        italic: load_font(crate::fonts::ITALIC, "italic")?,
        bold_italic: load_font(crate::fonts::BOLD_ITALIC, "bold italic")?,
    };
    let mono_bytes = mono_bytes()?;
    let mono = FontFamily {
        regular: load_font(&mono_bytes, "mono")?,
        bold: load_font(&mono_bytes, "mono bold")?,
        italic: load_font(&mono_bytes, "mono italic")?,
        bold_italic: load_font(&mono_bytes, "mono bold italic")?,
    };

    let mut pdf = Document::new(family);
    pdf.set_title(title);
    pdf.set_font_size(11);
    pdf.set_line_spacing(1.35);
    pdf.set_paper_size(PaperSize::A4);

    let mut decorator = genpdf::SimplePageDecorator::new();
    decorator.set_margins(Margins::all(20));
    pdf.set_page_decorator(decorator);

    let mono_for_doc = pdf.add_font_family(mono);

    let mut layout = LinearLayout::vertical();
    let mut first = true;

    for block in &doc.blocks {
        if !first {
            layout.push(Break::new(0.8));
        }
        first = false;

        match block {
            Block::Heading { level, spans } => {
                let size: u8 = match level {
                    1 => 22,
                    2 => 18,
                    3 => 15,
                    _ => 13,
                };
                let mut para = Paragraph::default();
                add_spans(
                    &mut para,
                    spans,
                    Style::new().bold().with_font_size(size),
                    mono_for_doc,
                );
                layout.push(para);
            }
            Block::Paragraph(spans) => {
                let mut para = Paragraph::default();
                add_spans(&mut para, spans, Style::new(), mono_for_doc);
                layout.push(para);
            }
            Block::Quote(spans) => {
                let mut para = Paragraph::default();
                add_spans(
                    &mut para,
                    spans,
                    Style::new()
                        .italic()
                        .with_color(Color::Rgb(90, 90, 100)),
                    mono_for_doc,
                );
                layout.push(PaddedElement::new(para, Margins::vh(0, 12)));
            }
            Block::Code { lang, text } => {
                if !lang.is_empty() {
                    let mut lp = Paragraph::default();
                    lp.push_styled(
                        lang,
                        Style::new()
                            .with_font_family(mono_for_doc)
                            .with_font_size(9)
                            .with_color(Color::Rgb(120, 120, 130)),
                    );
                    layout.push(lp);
                }
                let mut para = Paragraph::default();
                para.push_styled(
                    text.clone(),
                    Style::new()
                        .with_font_family(mono_for_doc)
                        .with_font_size(9),
                );
                layout.push(para);
            }
            Block::List { ordered, items } => {
                if *ordered {
                    let mut list = OrderedList::new();
                    for item in items {
                        let mut para = Paragraph::default();
                        add_spans(&mut para, item, Style::new(), mono_for_doc);
                        list.push(para);
                    }
                    layout.push(list);
                } else {
                    let mut list = UnorderedList::new();
                    for item in items {
                        let mut para = Paragraph::default();
                        add_spans(&mut para, item, Style::new(), mono_for_doc);
                        list.push(para);
                    }
                    layout.push(list);
                }
            }
            Block::Rule => {
                let mut para = Paragraph::default();
                para.push_styled(
                    "\u{2015}".repeat(40),
                    Style::new().with_color(Color::Rgb(170, 170, 180)),
                );
                layout.push(para);
            }
        }
    }

    if doc.blocks.is_empty() {
        layout.push(Paragraph::default());
    }

    pdf.push(layout);
    pdf.render_to_file(path)
        .map_err(|e| format!("export PDF: {e}"))
}

fn add_spans(
    para: &mut Paragraph,
    spans: &[Span],
    style: Style,
    mono: genpdf::fonts::FontFamily<genpdf::fonts::Font>,
) {
    for span in spans {
        match span {
            Span::Text(text) => {
                if !text.is_empty() {
                    para.push_styled(text.clone(), style);
                }
            }
            Span::Bold(inner) => add_spans(para, inner, style.bold(), mono),
            Span::Italic(inner) => add_spans(para, inner, style.italic(), mono),
            Span::Underline(inner) => add_spans(para, inner, style.italic(), mono),
            Span::Code(text) => {
                para.push_styled(
                    text.clone(),
                    style
                        .with_font_family(mono)
                        .with_font_size(style.font_size().saturating_sub(1).max(7)),
                );
            }
            Span::Link { url, label } => {
                para.push_styled(
                    label.clone(),
                    style.with_color(Color::Rgb(66, 84, 176)),
                );
                if url != label {
                    para.push_styled(
                        format!(" ({url})"),
                        Style::new()
                            .with_font_size(9)
                            .with_color(Color::Rgb(120, 120, 130)),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_sample_pdf() {
        let doc = crate::md::parse(
            "# Test PDF\n\nUn **gras**, un *italique*, un `code` et [un lien](https://exemple.org).\n\n- item un\n- item deux\n\n> une citation\n\n```rust\nfn main() {}\n```\n",
        );
        let path = std::env::temp_dir().join("rustdoc_test_export.pdf");
        let result = export(&doc, "Test PDF", &path);
        result.unwrap_or_else(|e| panic!("export échoué: {e}"));
        assert!(path.metadata().map(|m| m.len() > 0).unwrap_or(false));
        let _ = std::fs::remove_file(&path);
    }
}
