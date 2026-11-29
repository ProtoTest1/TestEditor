//! Inline markup: conversion between `Vec<Span>` and format-specific inline syntax.

use crate::model::{Format, Span};

// ---------------------------------------------------------------------------
// Serialization
// ---------------------------------------------------------------------------

pub fn serialize_inline(fmt: Format, spans: &[Span]) -> String {
    spans.iter().map(|s| serialize_span(fmt, s)).collect()
}

fn serialize_span(fmt: Format, span: &Span) -> String {
    match span {
        Span::Text(text) => escape_text(fmt, text),
        Span::Bold(inner) => wrap(fmt, serialize_children(fmt, inner), bold_delim(fmt)),
        Span::Italic(inner) => wrap(fmt, serialize_children(fmt, inner), italic_delim(fmt)),
        Span::Underline(inner) => wrap(
            fmt,
            serialize_children(fmt, inner),
            underline_delim(fmt),
        ),
        Span::Code(text) => {
            let (open, close) = code_delim(fmt);
            format!("{open}{text}{close}")
        }
        Span::Link { url, label } => serialize_link(fmt, url, label),
    }
}

fn serialize_children(fmt: Format, spans: &[Span]) -> String {
    serialize_inline(fmt, spans)
}

fn wrap(_fmt: Format, inner: String, delim: &str) -> String {
    format!("{delim}{inner}{delim}")
}

fn bold_delim(fmt: Format) -> &'static str {
    match fmt {
        Format::Markdown => "**",
        Format::AsciiDoc | Format::Org => "*",
    }
}

fn italic_delim(fmt: Format) -> &'static str {
    match fmt {
        Format::AsciiDoc => "_",
        Format::Org => "/",
        Format::Markdown => "*",
    }
}

fn underline_delim(fmt: Format) -> &'static str {
    match fmt {
        Format::Org => "_",
        _ => "_",
    }
}

fn code_delim(fmt: Format) -> (&'static str, &'static str) {
    match fmt {
        Format::Org => ("~", "~"),
        _ => ("`", "`"),
    }
}

fn serialize_link(fmt: Format, url: &str, label: &str) -> String {
    match fmt {
        Format::Markdown => format!("[{label}]({url})"),
        Format::Org => format!("[[{url}][{label}]]"),
        Format::AsciiDoc => {
            if url.starts_with("http://")
                || url.starts_with("https://")
                || url.starts_with("mailto:")
                || url.starts_with("ftp://")
                || url.starts_with("irc://")
            {
                format!("{url}[{label}]")
            } else {
                format!("link:{url}[{label}]")
            }
        }
    }
}

fn escape_text(fmt: Format, text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match (fmt, ch) {
            (Format::Markdown, '\\') => out.push_str("\\\\"),
            (Format::Markdown, '*') | (Format::Markdown, '_') | (Format::Markdown, '`') => {
                out.push('\\');
                out.push(ch);
            }
            (Format::Markdown, '[') => out.push_str("\\["),
            (Format::Markdown, ']') => out.push_str("\\]"),
            (Format::AsciiDoc, '\\') => out.push_str("\\\\"),
            (Format::AsciiDoc, '*') | (Format::AsciiDoc, '_') | (Format::AsciiDoc, '`') => {
                out.push('\\');
                out.push(ch);
            }
            (Format::Org, '\\') => out.push_str("\\\\"),
            _ => out.push(ch),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Parsing
// ---------------------------------------------------------------------------

pub fn parse_inline(fmt: Format, source: &str) -> Vec<Span> {
    match fmt {
        Format::Markdown => parse_md_inline(source),
        Format::Org | Format::AsciiDoc => parse_scanned_inline(fmt, source),
    }
}

pub fn parse_md_inline(source: &str) -> Vec<Span> {
    use pulldown_cmark::{Options, Parser};

    let mut builder = MdInlineBuilder::default();
    for event in Parser::new_ext(source, Options::empty()) {
        builder.feed(event);
    }
    builder.take()
}

/// Incremental builder for Markdown inline spans, fed with pulldown-cmark events.
pub struct MdInlineBuilder {
    stack: Vec<Vec<Span>>,
    link_url: Option<String>,
}

impl Default for MdInlineBuilder {
    fn default() -> Self {
        Self {
            stack: vec![Vec::new()],
            link_url: None,
        }
    }
}

impl MdInlineBuilder {
    pub fn feed(&mut self, event: pulldown_cmark::Event<'_>) {
        use pulldown_cmark::Event;
        match event {
            Event::Start(tag) => self.start(&tag),
            Event::End(tag) => self.end(&tag),
            Event::Text(t) => self.text(&t),
            Event::Code(t) => {
                self.stack
                    .last_mut()
                    .unwrap()
                    .push(Span::Code(t.to_string()));
            }
            Event::SoftBreak | Event::HardBreak => self.text(" "),
            _ => {}
        }
    }

    pub fn start(&mut self, tag: &pulldown_cmark::Tag<'_>) {
        match tag {
            pulldown_cmark::Tag::Strong => self.stack.push(Vec::new()),
            pulldown_cmark::Tag::Emphasis => self.stack.push(Vec::new()),
            pulldown_cmark::Tag::Link { dest_url, .. } => {
                self.link_url = Some(dest_url.to_string());
                self.stack.push(Vec::new());
            }
            _ => {}
        }
    }

    pub fn end(&mut self, tag: &pulldown_cmark::TagEnd) {
        match tag {
            pulldown_cmark::TagEnd::Strong => self.pop_into(Span::Bold),
            pulldown_cmark::TagEnd::Emphasis => self.pop_into(Span::Italic),
            pulldown_cmark::TagEnd::Link => {
                let url = self.link_url.take().unwrap_or_default();
                self.pop_into(|inner| {
                    let label = inner
                        .iter()
                        .map(|s| s.plain_text())
                        .collect::<Vec<_>>()
                        .concat();
                    Span::Link { url, label }
                });
            }
            _ => {}
        }
    }

    fn pop_into(&mut self, wrap: impl FnOnce(Vec<Span>) -> Span) {
        if let Some(inner) = self.stack.pop()
            && let Some(parent) = self.stack.last_mut() {
                parent.push(wrap(inner));
            }
    }

    pub fn text(&mut self, t: &str) {
        self.stack
            .last_mut()
            .unwrap()
            .push(Span::Text(t.to_string()));
    }

    pub fn code(&mut self, t: &str) {
        self.stack
            .last_mut()
            .unwrap()
            .push(Span::Code(t.to_string()));
    }

    pub fn clear(&mut self) {
        self.stack = vec![Vec::new()];
        self.link_url = None;
    }

    pub fn take(&mut self) -> Vec<Span> {
        let root = self.stack.first().cloned().unwrap_or_default();
        self.clear();
        root
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Marker {
    Bold,
    Italic,
    Underline,
    Code,
}

fn parse_scanned_inline(fmt: Format, source: &str) -> Vec<Span> {
    let chars: Vec<char> = source.chars().collect();
    let mut out = Vec::new();
    parse_scanned_run(fmt, &chars, 0, chars.len(), &mut out);
    merge_text_spans(out)
}

fn marker_for(fmt: Format, c: char) -> Option<Marker> {
    match (fmt, c) {
        (_, '*') => Some(Marker::Bold),
        (Format::Org, '/') => Some(Marker::Italic),
        (Format::AsciiDoc, '_') => Some(Marker::Italic),
        (Format::Org, '_') => Some(Marker::Underline),
        (_, '`') => Some(Marker::Code),
        (Format::Org, '~') => Some(Marker::Code),
        (Format::Org, '=') => Some(Marker::Code),
        _ => None,
    }
}

fn parse_scanned_run(fmt: Format, chars: &[char], start: usize, end: usize, out: &mut Vec<Span>) {
    let mut plain = String::new();
    let mut i = start;

    while i < end {
        if let Some((span, next)) = try_link(fmt, chars, i, end) {
            if !plain.is_empty() {
                out.push(Span::Text(std::mem::take(&mut plain)));
            }
            out.push(span);
            i = next;
            continue;
        }

        if let Some((marker, next)) = try_emphasis(fmt, chars, i, end) {
            if !plain.is_empty() {
                out.push(Span::Text(std::mem::take(&mut plain)));
            }
            match marker {
                Marker::Code => {
                    let inner: String = chars[i + 1..next].iter().collect();
                    out.push(Span::Code(inner));
                }
                Marker::Bold => {
                    let mut inner = Vec::new();
                    parse_scanned_run(fmt, chars, i + 1, next, &mut inner);
                    out.push(Span::Bold(inner));
                }
                Marker::Italic => {
                    let mut inner = Vec::new();
                    parse_scanned_run(fmt, chars, i + 1, next, &mut inner);
                    out.push(Span::Italic(inner));
                }
                Marker::Underline => {
                    let mut inner = Vec::new();
                    parse_scanned_run(fmt, chars, i + 1, next, &mut inner);
                    out.push(Span::Underline(inner));
                }
            }
            i = next + 1;
            continue;
        }

        if chars[i] == '\\' && i + 1 < end && "\\*_`/=~-[]()".contains(chars[i + 1]) {
            plain.push(chars[i + 1]);
            i += 2;
            continue;
        }

        plain.push(chars[i]);
        i += 1;
    }

    if !plain.is_empty() {
        out.push(Span::Text(plain));
    }
}

fn try_emphasis(
    fmt: Format,
    chars: &[char],
    i: usize,
    end: usize,
) -> Option<(Marker, usize)> {
    let marker = marker_for(fmt, chars[i])?;

    let before_ok = i == 0 || !chars[i - 1].is_alphanumeric();
    if !before_ok {
        return None;
    }

    let open = chars.get(i + 1)?;
    if open.is_whitespace() {
        return None;
    }

    let mut j = i + 1;
    while j < end {
        j += 1;
        if j >= end {
            return None;
        }
        if chars[j] == chars[i] && j > i + 1 && !chars[j - 1].is_whitespace() {
            let after_ok = j + 1 >= end || !chars[j + 1].is_alphanumeric();
            if after_ok {
                return Some((marker, j));
            }
        }
    }
    None
}

fn try_link(fmt: Format, chars: &[char], i: usize, end: usize) -> Option<(Span, usize)> {
    let rest: String = chars[i..end.min(chars.len())].iter().collect();
    match fmt {
        Format::Org => {
            if rest.starts_with("[[") {
                let mid = rest.find("][")?;
                let close = rest[mid + 2..].find("]]")?;
                let url: String = rest[2..mid].chars().collect();
                let label: String = rest[mid + 2..mid + 2 + close].chars().collect();
                let len = 2 + mid + 2 + close + 2;
                return Some((
                    Span::Link { url, label },
                    i + count_char_pos(chars, i, len),
                ));
            }
            None
        }
        Format::AsciiDoc => {
            let is_link = rest.starts_with("http://")
                || rest.starts_with("https://")
                || rest.starts_with("mailto:")
                || rest.starts_with("ftp://")
                || rest.starts_with("irc://")
                || rest.starts_with("link:");
            if !is_link {
                return None;
            }
            let url_end = rest
                .find(|c: char| c.is_whitespace() || c == '[')
                .unwrap_or(rest.len());
            let url: String = rest[..url_end].trim_end_matches('.').to_string();
            let mut consumed = url_end;
            if rest[url_end..].starts_with('[')
                && let Some(close_rel) = rest[url_end..].find(']') {
                    let label: String = rest[url_end + 1..url_end + close_rel].to_string();
                    consumed = url_end + close_rel + 1;
                    return Some((Span::Link { url, label }, i + count_char_pos(chars, i, consumed)));
                }
            Some((
                Span::Link {
                    url: url.clone(),
                    label: url,
                },
                i + count_char_pos(chars, i, consumed),
            ))
        }
        Format::Markdown => None,
    }
}

fn count_char_pos(chars: &[char], from: usize, byte_len: usize) -> usize {
    let mut consumed = 0;
    let mut idx = from;
    while idx < chars.len() && consumed < byte_len {
        consumed += chars[idx].len_utf8();
        idx += 1;
    }
    idx - from
}

fn merge_text_spans(spans: Vec<Span>) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    for span in spans {
        if let (Some(Span::Text(prev)), Span::Text(next)) = (out.last_mut(), &span) {
            prev.push_str(next);
        } else {
            out.push(span);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Raw-text helpers used by the WYSIWYG editor
// ---------------------------------------------------------------------------

/// Wraps the selected character range of `buf` with the markers for `span_kind`.
/// Returns the new buffer and the new selection (start, end) in char offsets.
pub fn wrap_selection(
    fmt: Format,
    buf: &str,
    sel: (usize, usize),
    span_kind: SpanKind,
    url: &str,
) -> (String, (usize, usize)) {
    let chars: Vec<char> = buf.chars().collect();
    let (a, b) = if sel.0 <= sel.1 { sel } else { (sel.1, sel.0) };
    let a = a.min(chars.len());
    let b = b.min(chars.len());

    let (open, close) = match span_kind {
        SpanKind::Bold => (bold_delim(fmt).to_string(), bold_delim(fmt).to_string()),
        SpanKind::Italic => (
            italic_delim(fmt).to_string(),
            italic_delim(fmt).to_string(),
        ),
        SpanKind::Underline => (underline_delim(fmt).to_string(), underline_delim(fmt).to_string()),
        SpanKind::Code => {
            let (o, c) = code_delim(fmt);
            (o.to_string(), c.to_string())
        }
        SpanKind::Link => {
            let label: String = chars[a..b].iter().collect();
            let serialized = serialize_link(fmt, url, &label);
            let mut out: String = chars[..a].iter().collect();
            out.push_str(&serialized);
            out.extend(chars[b..].iter());
            let start = out.chars().count() - chars[b..].len();
            let end = start;
            return (out, (start, end));
        }
    };

    let selected: String = chars[a..b].iter().collect();
    let inner = if selected.starts_with(&open)
        && selected.ends_with(&close)
        && selected.len() >= open.len() + close.len()
    {
        selected[open.len()..selected.len() - close.len()].to_string()
    } else {
        selected
    };

    let mut out: String = chars[..a].iter().collect();
    out.push_str(&open);
    out.push_str(&inner);
    out.push_str(&close);
    out.extend(chars[b..].iter());

    let start = chars[..a].len() + open.chars().count();
    let end = start + inner.chars().count();
    (out, (start, end))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum SpanKind {
    Bold,
    Italic,
    Underline,
    Code,
    Link,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_org_inline() {
        let spans = parse_inline(Format::Org, "du *gras* et /italique/ et ~code~");
        assert!(spans.iter().any(|s| matches!(s, Span::Bold(_))));
        assert!(spans.iter().any(|s| matches!(s, Span::Italic(_))));
        assert!(spans.iter().any(|s| matches!(s, Span::Code(_))));
    }

    #[test]
    fn parse_adoc_inline() {
        let spans = parse_inline(Format::AsciiDoc, "du *gras* et _italique_ et `code`");
        assert!(spans.iter().any(|s| matches!(s, Span::Bold(_))));
        assert!(spans.iter().any(|s| matches!(s, Span::Italic(_))));
        assert!(spans.iter().any(|s| matches!(s, Span::Code(_))));
    }

    #[test]
    fn org_link() {
        let spans = parse_inline(Format::Org, "voir [[https://orgmode.org][Org]] ici");
        match &spans[1] {
            Span::Link { url, label } => {
                assert_eq!(url, "https://orgmode.org");
                assert_eq!(label, "Org");
            }
            other => panic!("attendu lien, obtenu {other:?}"),
        }
    }

    #[test]
    fn adoc_link() {
        let spans = parse_inline(Format::AsciiDoc, "voir https://asciidoc.org[AsciiDoc] ici");
        match &spans[1] {
            Span::Link { url, label } => {
                assert_eq!(url, "https://asciidoc.org");
                assert_eq!(label, "AsciiDoc");
            }
            other => panic!("attendu lien, obtenu {other:?}"),
        }
    }

    #[test]
    fn serialize_roundtrip() {
        for fmt in [Format::Markdown, Format::Org, Format::AsciiDoc] {
            let spans = vec![
                Span::Text("du texte ".into()),
                Span::Bold(vec![Span::Text("gras".into())]),
                Span::Text(" et ".into()),
                Span::Italic(vec![Span::Text("ital".into())]),
                Span::Text(" et ".into()),
                Span::Code("code()".into()),
                Span::Text(" puis ".into()),
                Span::Link {
                    url: "https://exemple.org".into(),
                    label: "un lien".into(),
                },
            ];
            let serialized = serialize_inline(fmt, &spans);
            let reparsed = parse_inline(fmt, &serialized);
            assert_eq!(spans_plain(&reparsed), spans_plain(&spans));
        }
    }

    fn spans_plain(spans: &[Span]) -> String {
        spans
            .iter()
            .map(|s| s.plain_text())
            .collect::<Vec<_>>()
            .concat()
    }

    #[test]
    fn wrap_selection_bold() {
        let (buf, sel) = wrap_selection(
            Format::Markdown,
            "hello world",
            (6, 11),
            SpanKind::Bold,
            "",
        );
        assert_eq!(buf, "hello **world**");
        assert_eq!(sel, (8, 13));
    }
}
