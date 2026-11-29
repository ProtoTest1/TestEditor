//! AsciiDoc <-> document model.

use crate::inline;
use crate::model::{Block, Doc, Format, Span};

pub fn parse(source: &str) -> Doc {
    let mut blocks: Vec<Block> = Vec::new();
    let mut para: Vec<String> = Vec::new();
    let lines: Vec<&str> = source.lines().collect();
    let mut i = 0;

    fn flush_para(blocks: &mut Vec<Block>, para: &mut Vec<String>) {
        if !para.is_empty() {
            let text = para.join(" ");
            blocks.push(Block::Paragraph(inline::parse_inline(
                Format::AsciiDoc,
                &text,
            )));
            para.clear();
        }
    }

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            flush_para(&mut blocks, &mut para);
            i += 1;
            continue;
        }

        if let Some(level) = heading_level(trimmed) {
            flush_para(&mut blocks, &mut para);
            let rest = trimmed[level..].trim();
            blocks.push(Block::Heading {
                level: level as u8,
                spans: inline::parse_inline(Format::AsciiDoc, rest),
            });
            i += 1;
            continue;
        }

        if trimmed.starts_with("[source") && trimmed.ends_with(']') {
            flush_para(&mut blocks, &mut para);
            let lang = trimmed
                .trim_start_matches("[source")
                .trim_start_matches(',')
                .trim_end_matches(']')
                .split(',')
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            i += 1;
            if i < lines.len() && lines[i].trim() == "----" {
                i += 1;
                let mut text = String::new();
                while i < lines.len() && lines[i].trim() != "----" {
                    text.push_str(lines[i]);
                    text.push('\n');
                    i += 1;
                }
                i += 1;
                blocks.push(Block::Code { lang, text });
            }
            continue;
        }

        if trimmed == "----" {
            flush_para(&mut blocks, &mut para);
            i += 1;
            let mut text = String::new();
            while i < lines.len() && lines[i].trim() != "----" {
                text.push_str(lines[i]);
                text.push('\n');
                i += 1;
            }
            i += 1;
            blocks.push(Block::Code {
                lang: String::new(),
                text,
            });
            continue;
        }

        if trimmed == "____" {
            flush_para(&mut blocks, &mut para);
            i += 1;
            let mut quote: Vec<String> = Vec::new();
            while i < lines.len() && lines[i].trim() != "____" {
                quote.push(lines[i].trim().to_string());
                i += 1;
            }
            i += 1;
            blocks.push(Block::Quote(inline::parse_inline(
                Format::AsciiDoc,
                &quote.join(" "),
            )));
            continue;
        }

        if trimmed.starts_with("> ") || trimmed == ">" {
            flush_para(&mut blocks, &mut para);
            let mut quote: Vec<String> = Vec::new();
            while i < lines.len() && (lines[i].trim().starts_with("> ") || lines[i].trim() == ">")
            {
                quote.push(lines[i].trim().trim_start_matches('>').trim().to_string());
                i += 1;
            }
            blocks.push(Block::Quote(inline::parse_inline(
                Format::AsciiDoc,
                &quote.join(" "),
            )));
            continue;
        }

        if trimmed == "'''" {
            flush_para(&mut blocks, &mut para);
            blocks.push(Block::Rule);
            i += 1;
            continue;
        }

        if trimmed.starts_with(":") && trimmed.contains(':') && !trimmed.starts_with("::") {
            // Attribute line (e.g. :toc:) — skip.
            i += 1;
            continue;
        }

        if trimmed.starts_with("[") && trimmed.ends_with("]") && trimmed.len() > 2 {
            // Other block attribute (e.g. [NOTE]) — skip.
            i += 1;
            continue;
        }

        if trimmed.starts_with(". ")
            || trimmed.starts_with("- ")
            || trimmed.starts_with("* ")
        {
            flush_para(&mut blocks, &mut para);
            let (ordered, _marker_len) = if trimmed.starts_with(". ") {
                (false, 2)
            } else {
                ordered_marker(trimmed).map(|n| (true, n)).unwrap_or((false, 2))
            };
            let mut items: Vec<Vec<Span>> = Vec::new();
            while i < lines.len() {
                let t = lines[i].trim();
                let is_item = t.starts_with(". ")
                    || t.starts_with("- ")
                    || t.starts_with("* ")
                    || ordered_marker(t).is_some();
                let same_kind = if ordered {
                    ordered_marker(t).is_some()
                } else {
                    t.starts_with(". ") || t.starts_with("- ") || t.starts_with("* ")
                };
                if is_item && same_kind {
                    let ml = if ordered {
                        ordered_marker(t).unwrap_or(2)
                    } else {
                        2
                    };
                    items.push(inline::parse_inline(Format::AsciiDoc, t[ml..].trim()));
                    i += 1;
                } else {
                    break;
                }
            }
            blocks.push(Block::List { ordered, items });
            continue;
        }

        if let Some(n) = ordered_marker(trimmed) {
            flush_para(&mut blocks, &mut para);
            let mut items: Vec<Vec<Span>> = Vec::new();
            while i < lines.len() {
                let t = lines[i].trim();
                if let Some(m) = ordered_marker(t) {
                    items.push(inline::parse_inline(Format::AsciiDoc, t[m..].trim()));
                    i += 1;
                } else {
                    break;
                }
            }
            blocks.push(Block::List {
                ordered: true,
                items,
            });
            let _ = n;
            continue;
        }

        para.push(trimmed.to_string());
        i += 1;
    }

    flush_para(&mut blocks, &mut para);
    Doc { blocks }
}

fn heading_level(trimmed: &str) -> Option<usize> {
    let equals = trimmed.chars().take_while(|&c| c == '=').count();
    if (1..=5).contains(&equals) && trimmed[equals..].starts_with(' ') {
        Some(equals)
    } else {
        None
    }
}

fn ordered_marker(trimmed: &str) -> Option<usize> {
    let digits = trimmed.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 {
        let rest: String = trimmed.chars().skip(digits).take(2).collect();
        if rest.starts_with(". ") || rest.starts_with(") ") {
            return Some(digits + 2);
        }
    }
    None
}

pub fn serialize(doc: &Doc) -> String {
    let mut out = String::new();
    for (i, block) in doc.blocks.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        match block {
            Block::Heading { level, spans } => {
                out.push_str(&"=".repeat((*level as usize).max(1)));
                out.push(' ');
                out.push_str(&inline::serialize_inline(Format::AsciiDoc, spans));
                out.push('\n');
            }
            Block::Paragraph(spans) => {
                out.push_str(&inline::serialize_inline(Format::AsciiDoc, spans));
                out.push('\n');
            }
            Block::Quote(spans) => {
                out.push_str("____\n");
                out.push_str(&inline::serialize_inline(Format::AsciiDoc, spans));
                out.push('\n');
                out.push_str("____\n");
            }
            Block::Code { lang, text } => {
                if !lang.is_empty() {
                    out.push_str(&format!("[source,{}]\n", lang));
                }
                out.push_str("----\n");
                out.push_str(text);
                if !text.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str("----\n");
            }
            Block::List { ordered, items } => {
                for (n, item) in items.iter().enumerate() {
                    if *ordered {
                        out.push_str(&format!("{}. ", n + 1));
                    } else {
                        out.push_str("* ");
                    }
                    out.push_str(&inline::serialize_inline(Format::AsciiDoc, item));
                    out.push('\n');
                }
            }
            Block::Rule => out.push_str("'''\n"),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Block;

    #[test]
    fn parse_blocks() {
        let doc = parse(
            "= Titre\n\nUn *gras* et _italique_ et `code`.\n\n* un\n* deux\n\n1. one\n2. two\n\n____\ncitation\n____\n\n[source,rust]\n----\nfn x() {}\n----\n\n'''\n",
        );
        assert!(matches!(doc.blocks[0], Block::Heading { level: 1, .. }));
        assert!(matches!(doc.blocks[1], Block::Paragraph(_)));
        assert!(matches!(doc.blocks[2], Block::List { ordered: false, .. }));
        assert!(matches!(doc.blocks[3], Block::List { ordered: true, .. }));
        assert!(matches!(doc.blocks[4], Block::Quote(_)));
        assert!(matches!(doc.blocks[5], Block::Code { ref lang, .. } if lang == "rust"));
        assert!(matches!(doc.blocks[6], Block::Rule));
    }

    #[test]
    fn serialize_is_stable() {
        let src = "= Titre\n\nDu *gras* et https://asciidoc.org[un lien].\n\n* élément un\n* élément deux\n\n1. premier\n2. second\n\n____\nune citation\n____\n\n----\nlet a = 1;\n----\n";
        let s1 = serialize(&parse(src));
        let s2 = serialize(&parse(&s1));
        assert_eq!(s1, s2);
    }
}
