//! Org-mode <-> document model.

use crate::inline;
use crate::model::{Block, Doc, Format, Span};

pub fn parse(source: &str) -> Doc {
    let mut blocks: Vec<Block> = Vec::new();
    let mut para: Vec<String> = Vec::new();

    let mut i = 0;
    let lines: Vec<&str> = source.lines().collect();

    fn flush_para(blocks: &mut Vec<Block>, para: &mut Vec<String>) {
        if !para.is_empty() {
            let text = para.join(" ");
            blocks.push(Block::Paragraph(inline::parse_inline(Format::Org, &text)));
            para.clear();
        }
    }

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim_start();

        if let Some(level) = heading_level(trimmed) {
            flush_para(&mut blocks, &mut para);
            let rest = trimmed[level..].trim_start();
            let rest = strip_todo(rest);
            blocks.push(Block::Heading {
                level: level as u8,
                spans: inline::parse_inline(Format::Org, rest),
            });
            i += 1;
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("#+BEGIN_SRC") {
            flush_para(&mut blocks, &mut para);
            let lang = rest
                .trim_start_matches(':')
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_string();
            let mut text = String::new();
            i += 1;
            while i < lines.len() && !lines[i].trim_start().starts_with("#+END_SRC") {
                text.push_str(lines[i]);
                text.push('\n');
                i += 1;
            }
            i += 1;
            blocks.push(Block::Code { lang, text });
            continue;
        }

        if trimmed.starts_with("#+BEGIN_QUOTE") {
            flush_para(&mut blocks, &mut para);
            let mut quote: Vec<String> = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].trim_start().starts_with("#+END_QUOTE") {
                quote.push(lines[i].trim().to_string());
                i += 1;
            }
            i += 1;
            blocks.push(Block::Quote(inline::parse_inline(
                Format::Org,
                &quote.join(" "),
            )));
            continue;
        }

        if trimmed == "#+BEGIN_CENTER" {
            i += 1;
            while i < lines.len() && !lines[i].trim_start().starts_with("#+END_CENTER") {
                i += 1;
            }
            i += 1;
            continue;
        }

        if trimmed.starts_with("#+") || trimmed.starts_with("# ") {
            i += 1;
            continue;
        }

        if trimmed == "+" || trimmed == "-" {
            flush_para(&mut blocks, &mut para);
            blocks.push(Block::Rule);
            i += 1;
            continue;
        }

        if is_list_item(trimmed) {
            flush_para(&mut blocks, &mut para);
            let (ordered, m_len) = list_marker(trimmed);
            let mut items: Vec<Vec<Span>> = Vec::new();
            while i < lines.len() {
                let l = lines[i];
                let t = l.trim_start();
                if let Some(cont) = t.strip_prefix("  ")
                    && !is_list_item(cont.trim_start()) && !cont.trim_start().is_empty()
                        && let Some(last) = items.last_mut() {
                            last.push(Span::Text(" ".into()));
                            last.extend(inline::parse_inline(
                                Format::Org,
                                cont.trim_start(),
                            ));
                            i += 1;
                            continue;
                        }
                if is_list_item(t) && list_marker(t).0 == ordered {
                    let content = t[m_len..].trim();
                    items.push(inline::parse_inline(Format::Org, content));
                    i += 1;
                } else {
                    break;
                }
            }
            blocks.push(Block::List { ordered, items });
            continue;
        }

        if trimmed.is_empty() {
            flush_para(&mut blocks, &mut para);
            i += 1;
            continue;
        }

        para.push(trimmed.to_string());
        i += 1;
    }

    flush_para(&mut blocks, &mut para);
    Doc { blocks }
}

fn heading_level(trimmed: &str) -> Option<usize> {
    let stars = trimmed.chars().take_while(|&c| c == '*').count();
    if (1..=6).contains(&stars)
        && trimmed[stars..].starts_with(' ')
        && trimmed[stars..].chars().nth(1) != Some('*')
    {
        Some(stars)
    } else {
        None
    }
}

fn strip_todo(s: &str) -> &str {
    for kw in ["TODO", "DONE", "WAITING", "CANCELLED", "NEXT", "IN-PROGRESS"] {
        if let Some(rest) = s.strip_prefix(kw)
            .filter(|r| r.starts_with(' '))
        {
            return rest.trim_start();
        }
    }
    s
}

fn is_list_item(trimmed: &str) -> bool {
    trimmed.starts_with("- ")
        || trimmed.starts_with("+ ")
        || trimmed.starts_with("* ")
        || ordered_marker_len(trimmed) > 0
}

fn list_marker(trimmed: &str) -> (bool, usize) {
    let n = ordered_marker_len(trimmed);
    if n > 0 {
        (true, n)
    } else {
        (false, 2)
    }
}

#[allow(dead_code)]
fn marker_len(trimmed: &str) -> usize {
    if ordered_marker_len(trimmed) > 0 {
        ordered_marker_len(trimmed)
    } else {
        2
    }
}

fn ordered_marker_len(trimmed: &str) -> usize {
    let digits = trimmed.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 {
        let rest: String = trimmed.chars().skip(digits).take(2).collect();
        if rest.starts_with(". ") || rest.starts_with(") ") {
            return digits + 2;
        }
    }
    0
}

pub fn serialize(doc: &Doc) -> String {
    let mut out = String::new();
    for (i, block) in doc.blocks.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        match block {
            Block::Heading { level, spans } => {
                out.push_str(&"*".repeat(*level as usize));
                out.push(' ');
                out.push_str(&inline::serialize_inline(Format::Org, spans));
                out.push('\n');
            }
            Block::Paragraph(spans) => {
                out.push_str(&inline::serialize_inline(Format::Org, spans));
                out.push('\n');
            }
            Block::Quote(spans) => {
                out.push_str("#+BEGIN_QUOTE\n");
                out.push_str(&inline::serialize_inline(Format::Org, spans));
                out.push('\n');
                out.push_str("#+END_QUOTE\n");
            }
            Block::Code { lang, text } => {
                out.push_str("#+BEGIN_SRC");
                if !lang.is_empty() {
                    out.push(' ');
                    out.push_str(lang);
                }
                out.push('\n');
                out.push_str(text);
                if !text.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str("#+END_SRC\n");
            }
            Block::List { ordered, items } => {
                for (n, item) in items.iter().enumerate() {
                    if *ordered {
                        out.push_str(&format!("{}. ", n + 1));
                    } else {
                        out.push_str("- ");
                    }
                    out.push_str(&inline::serialize_inline(Format::Org, item));
                    out.push('\n');
                }
            }
            Block::Rule => out.push_str("-\n"),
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
            "* Titre\n\nUn *gras* et /italique/ et ~code~.\n\n- un\n- deux\n\n1. one\n2. two\n\n#+BEGIN_QUOTE\ncitation\n#+END_QUOTE\n\n#+BEGIN_SRC rust\nfn x() {}\n#+END_SRC\n",
        );
        assert!(matches!(doc.blocks[0], Block::Heading { level: 1, .. }));
        assert!(matches!(doc.blocks[1], Block::Paragraph(_)));
        assert!(matches!(doc.blocks[2], Block::List { ordered: false, .. }));
        assert!(matches!(doc.blocks[3], Block::List { ordered: true, .. }));
        assert!(matches!(doc.blocks[4], Block::Quote(_)));
        assert!(matches!(doc.blocks[5], Block::Code { ref lang, .. } if lang == "rust"));
    }

    #[test]
    fn serialize_is_stable() {
        let src = "* Titre\n\nDu *gras* et un [[https://orgmode.org][lien Org]].\n\n- élément un\n- élément deux\n\n1. premier\n2. second\n\n#+BEGIN_QUOTE\nune citation\n#+END_QUOTE\n\n#+BEGIN_SRC rust\nlet a = 1;\n#+END_SRC\n";
        let s1 = serialize(&parse(src));
        let s2 = serialize(&parse(&s1));
        assert_eq!(s1, s2);
    }

    #[test]
    fn headings_and_todo() {
        let doc = parse("** TODO faire un truc\n\ndétail");
        assert!(matches!(doc.blocks[0], Block::Heading { level: 2, .. }));
    }
}
