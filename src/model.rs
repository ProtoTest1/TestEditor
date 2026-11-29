//! Document model shared by all supported formats (Markdown, Org, AsciiDoc).

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    #[default]
    Markdown,
    Org,
    AsciiDoc,
}

impl Format {
    pub fn label(self) -> &'static str {
        match self {
            Format::Markdown => "Markdown",
            Format::Org => "Org",
            Format::AsciiDoc => "AsciiDoc",
        }
    }

    #[allow(dead_code)]
    pub fn extension(self) -> &'static str {
        match self {
            Format::Markdown => "md",
            Format::Org => "org",
            Format::AsciiDoc => "adoc",
        }
    }

    pub fn from_path(path: &std::path::Path) -> Format {
        match path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "org" => Format::Org,
            "adoc" | "asciidoc" | "asc" => Format::AsciiDoc,
            _ => Format::Markdown,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Doc {
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading { level: u8, spans: Vec<Span> },
    Paragraph(Vec<Span>),
    Quote(Vec<Span>),
    Code { lang: String, text: String },
    List { ordered: bool, items: Vec<Vec<Span>> },
    Rule,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Span {
    Text(String),
    Bold(Vec<Span>),
    Italic(Vec<Span>),
    Underline(Vec<Span>),
    Code(String),
    Link { url: String, label: String },
}

impl Span {
    pub fn plain_text(&self) -> String {
        match self {
            Span::Text(t) => t.clone(),
            Span::Bold(s) | Span::Italic(s) | Span::Underline(s) => s
                .iter()
                .map(|s| s.plain_text())
                .collect::<Vec<_>>()
                .concat(),
            Span::Code(t) => t.clone(),
            Span::Link { label, .. } => label.clone(),
        }
    }
}

pub fn spans_plain_text(spans: &[Span]) -> String {
    spans.iter().map(|s| s.plain_text()).collect()
}

impl Doc {
    pub fn plain_text(&self) -> String {
        self.blocks
            .iter()
            .map(|b| match b {
                Block::Heading { spans, .. }
                | Block::Paragraph(spans)
                | Block::Quote(spans) => spans_plain_text(spans),
                Block::Code { text, .. } => text.clone(),
                Block::List { items, .. } => items
                    .iter()
                    .map(|s| spans_plain_text(s))
                    .collect::<Vec<_>>()
                    .join("\n"),
                Block::Rule => String::new(),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn word_count(&self) -> usize {
        self.plain_text().split_whitespace().count()
    }

    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.blocks.len() <= 1
            && self.blocks.first().map(is_block_empty).unwrap_or(true)
    }
}

#[allow(dead_code)]
fn is_block_empty(block: &Block) -> bool {
    match block {
        Block::Heading { spans, .. } | Block::Paragraph(spans) | Block::Quote(spans) => {
            spans_plain_text(spans).trim().is_empty()
        }
        Block::Code { text, .. } => text.trim().is_empty(),
        Block::List { items, .. } => items
            .iter()
            .all(|s| spans_plain_text(s).trim().is_empty()),
        Block::Rule => false,
    }
}
