//! Markdown <-> document model, via pulldown-cmark.

use crate::inline;
use crate::model::{Block, Doc, Format, Span};

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

pub fn parse(source: &str) -> Doc {
    let parser = Parser::new_ext(source, Options::empty());
    let mut blocks: Vec<Block> = Vec::new();
    let mut stack: Vec<Container> = Vec::new();
    let mut inline_builder = inline::MdInlineBuilder::default();
    let mut pending_heading: Option<u8> = None;
    let mut code_lang = String::new();
    let mut code_text = String::new();
    let mut in_code = false;

    enum Container {
        Quote(Vec<Span>),
        List {
            ordered: bool,
            items: Vec<Vec<Span>>,
            cur: Vec<Span>,
        },
    }

    /// Pushes a finished block either into the innermost open container or at
    /// the top level.
    fn push_block(blocks: &mut Vec<Block>, stack: &mut [Container], block: Block) {
        match stack.last_mut() {
            Some(Container::Quote(spans)) => match block {
                Block::Paragraph(inner) => {
                    if !spans.is_empty() {
                        spans.push(Span::Text(" ".into()));
                    }
                    spans.extend(inner);
                }
                Block::Quote(inner) => {
                    if !spans.is_empty() {
                        spans.push(Span::Text(" ".into()));
                    }
                    spans.extend(inner);
                }
                Block::List { items, .. } => {
                    let text = items
                        .iter()
                        .map(|s| {
                            s.iter()
                                .map(|s| s.plain_text())
                                .collect::<Vec<_>>()
                                .concat()
                        })
                        .collect::<Vec<_>>()
                        .join(" ");
                    if !spans.is_empty() {
                        spans.push(Span::Text(" ".into()));
                    }
                    spans.push(Span::Text(text));
                }
                _ => {}
            },
            Some(Container::List { cur, .. }) => match block {
                Block::Paragraph(inner) => {
                    if !cur.is_empty() {
                        cur.push(Span::Text(" ".into()));
                    }
                    cur.extend(inner);
                }
                Block::List { items, .. } => {
                    let text = items
                        .iter()
                        .map(|s| {
                            s.iter()
                                .map(|s| s.plain_text())
                                .collect::<Vec<_>>()
                                .concat()
                        })
                        .collect::<Vec<_>>()
                        .join(" ");
                    if !cur.is_empty() {
                        cur.push(Span::Text(" ".into()));
                    }
                    cur.push(Span::Text(text));
                }
                _ => {}
            },
            None => blocks.push(block),
        }
    }

    fn inline_text(spans: &[Span]) -> String {
        spans
            .iter()
            .map(|s| s.plain_text())
            .collect::<Vec<_>>()
            .concat()
    }

    for event in parser {
        match event {
            Event::Start(tag) => match &tag {
                Tag::Strong | Tag::Emphasis | Tag::Link { .. } => inline_builder.start(&tag),
                Tag::Paragraph => {}
                Tag::Heading { level, .. } => {
                    pending_heading = Some(*level as u8);
                }
                Tag::BlockQuote(_) => stack.push(Container::Quote(Vec::new())),
                Tag::List(start) => stack.push(Container::List {
                    ordered: start.is_some(),
                    items: Vec::new(),
                    cur: Vec::new(),
                }),
                Tag::Item => {
                    if let Some(Container::List { cur, .. }) = stack.last_mut() {
                        cur.clear();
                    }
                }
                Tag::CodeBlock(kind) => {
                    in_code = true;
                    code_text.clear();
                    code_lang = match kind {
                        CodeBlockKind::Fenced(lang) => lang.to_string(),
                        CodeBlockKind::Indented => String::new(),
                    };
                }
                _ => {}
            },
            Event::End(tag) => match &tag {
                TagEnd::Strong | TagEnd::Emphasis | TagEnd::Link => inline_builder.end(&tag),
                TagEnd::Paragraph => {
                    let spans = inline_builder.take();
                    if spans.is_empty() {
                        continue;
                    }
                    match stack.last_mut() {
                        Some(Container::Quote(quote_spans)) => {
                            if !quote_spans.is_empty() {
                                quote_spans.push(Span::Text(" ".into()));
                            }
                            quote_spans.extend(spans);
                        }
                        Some(Container::List { cur, .. }) => cur.extend(spans),
                        None => blocks.push(Block::Paragraph(spans)),
                    }
                }
                TagEnd::Heading(_) => {
                    let level = pending_heading.take().unwrap_or(1).min(6);
                    let spans = inline_builder.take();
                    match stack.last_mut() {
                        Some(Container::Quote(quote_spans)) => {
                            if !quote_spans.is_empty() {
                                quote_spans.push(Span::Text(" ".into()));
                            }
                            quote_spans.push(Span::Text(inline_text(&spans)));
                        }
                        Some(Container::List { cur, .. }) => {
                            cur.push(Span::Text(inline_text(&spans)));
                        }
                        None => blocks.push(Block::Heading { level, spans }),
                    }
                }
                TagEnd::BlockQuote(_) => {
                    if let Some(Container::Quote(inner)) = stack.pop() {
                        push_block(&mut blocks, &mut stack, Block::Quote(inner));
                    }
                }
                TagEnd::List(_) => {
                    if let Some(Container::List { ordered, mut items, mut cur }) = stack.pop() {
                        if !cur.is_empty() {
                            items.push(std::mem::take(&mut cur));
                        }
                        push_block(&mut blocks, &mut stack, Block::List { ordered, items });
                    }
                }
                TagEnd::Item => {
                    if let Some(Container::List { items, cur, .. }) = stack.last_mut() {
                        items.push(std::mem::take(cur));
                    }
                }
                TagEnd::CodeBlock => {
                    in_code = false;
                    push_block(
                        &mut blocks,
                        &mut stack,
                        Block::Code {
                            lang: std::mem::take(&mut code_lang),
                            text: code_text.trim_end_matches('\n').to_string(),
                        },
                    );
                }
                _ => {}
            },
            Event::Text(t) => {
                if in_code {
                    code_text.push_str(&t);
                } else {
                    inline_builder.text(&t);
                }
            }
            Event::Code(t) => inline_builder.code(&t),
            Event::Rule => push_block(&mut blocks, &mut stack, Block::Rule),
            _ => {}
        }
    }

    Doc { blocks }
}

pub fn serialize(doc: &Doc) -> String {
    let mut out = String::new();
    for (i, block) in doc.blocks.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        match block {
            Block::Heading { level, spans } => {
                out.push_str(&"#".repeat(*level as usize));
                out.push(' ');
                out.push_str(&inline::serialize_inline(Format::Markdown, spans));
                out.push('\n');
            }
            Block::Paragraph(spans) => {
                out.push_str(&inline::serialize_inline(Format::Markdown, spans));
                out.push('\n');
            }
            Block::Quote(spans) => {
                let rendered = inline::serialize_inline(Format::Markdown, spans);
                for line in rendered.lines() {
                    out.push_str("> ");
                    out.push_str(line);
                    out.push('\n');
                }
            }
            Block::Code { lang, text } => {
                out.push_str("```");
                out.push_str(lang);
                out.push('\n');
                out.push_str(text);
                out.push('\n');
                out.push_str("```\n");
            }
            Block::List { ordered, items } => {
                for (n, item) in items.iter().enumerate() {
                    if *ordered {
                        out.push_str(&format!("{}. ", n + 1));
                    } else {
                        out.push_str("- ");
                    }
                    out.push_str(&inline::serialize_inline(Format::Markdown, item));
                    out.push('\n');
                }
            }
            Block::Rule => out.push_str("---\n"),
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
            "# Titre\n\nBonjour **monde** et *italique* et `code`.\n\n- un\n- deux\n\n1. one\n2. two\n\n> une citation\n\n```rust\nfn x() {}\n```\n\n---\n",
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
    fn parse_inline_styles() {
        let doc = parse("texte **gras** et *ital* et `mono`.");
        match &doc.blocks[0] {
            Block::Paragraph(spans) => {
                assert!(spans.iter().any(|s| matches!(s, Span::Bold(_))));
                assert!(spans.iter().any(|s| matches!(s, Span::Italic(_))));
                assert!(spans.iter().any(|s| matches!(s, Span::Code(_))));
            }
            _ => panic!("attendu paragraphe"),
        }
    }

    #[test]
    fn serialize_is_stable() {
        let src = "# Titre\n\nUn **gras** et un [lien](https://exemple.org).\n\n- élément *un*\n- élément deux\n\n1. premier\n2. second\n\n> citation *forte*\n\n```js\nlet a = 1;\n```\n\n---\n";
        let s1 = serialize(&parse(src));
        let s2 = serialize(&parse(&s1));
        assert_eq!(s1, s2);
    }

    #[test]
    fn link_preserved() {
        let doc = parse("voir [Rust](https://www.rust-lang.org) ici");
        match &doc.blocks[0] {
            Block::Paragraph(spans) => match &spans[1] {
                Span::Link { url, label } => {
                    assert_eq!(url, "https://www.rust-lang.org");
                    assert_eq!(label, "Rust");
                }
                other => panic!("attendu lien, obtenu {other:?}"),
            },
            _ => panic!(),
        }
    }
}
