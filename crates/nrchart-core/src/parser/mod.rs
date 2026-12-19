//! Source grammar and diagnostics. Compiled independently in the adapter test.
use std::collections::BTreeMap;

mod diagnostics;
mod items;
mod policy;
use crate::{
    builder::{recovery::Target, *},
    AspectKind, Body, Chart, Diagnostic, Longitude, Mode, Sign,
};

#[derive(Default)]
struct Site<'a> {
    first: Token<'a>,
    value: Token<'a>,
    last: Token<'a>,
    retrograde: Token<'a>,
    kinds: Vec<Token<'a>>,
}

enum Block<'a> {
    Settings(&'a mut ChartBuilder),
    Wheel(&'a mut WheelBuilder, String),
    Layer(&'a mut LayerBuilder),
    Closed,
}

/// Parses an NRChart v0.5 document and reports diagnostics in source order.
pub fn parse(source: &str) -> Result<Chart, Vec<Diagnostic>> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut builder = ChartBuilder::new();
    let mut diagnostics = Vec::new();
    let mut delayed = Vec::new();
    // Only meaningful lines need token storage, even after long comment runs.
    let mut sites = BTreeMap::new();
    let mut manual = Vec::new();
    let mut asc_tokens = Vec::new();
    let mut chart_seen = false;
    let mut settings_seen = false;
    let mut closed = false;
    let mut lines = source.lines().enumerate().peekable();
    while let Some(&(i, src)) = lines.peek() {
        let mut line = Line::new(i + 1, src, &mut diagnostics);
        let Some(first) = line.next_token() else {
            lines.next();
            continue;
        };
        let key = first.text.to_ascii_lowercase();
        let at = Origin(i + 1);
        let site = remember(&mut sites, at, first);
        let mut opening = None;
        let mut block = match key.as_str() {
            "settings" => {
                lines.next();
                if settings_seen || chart_seen {
                    line.error(
                        first.column,
                        "settings must appear once at most, before the chart",
                    )
                }
                settings_seen = true;
                line.finish("settings");
                opening = Some("settings");
                Block::Settings(&mut builder)
            }
            "chart" | "natal" => {
                lines.next();
                chart_seen = true;
                if key == "natal" {
                    line.error(
                        first.column,
                        format!(
                            "'{}' is no longer supported; write 'chart' instead",
                            first.text
                        ),
                    )
                }
                let title = line.quoted("title");
                let mut id = None;
                if let Some(t) = line.next_token() {
                    if t.text.eq_ignore_ascii_case("as") {
                        opening = Some(key.as_str());
                        site.last = line.argument(t);
                        id = Some(site.last.text);
                        line.finish("header");
                    } else {
                        line.trailing(t, if title.is_some() { "title" } else { "header" })
                    }
                }
                let name = id
                    .filter(|id| validate_id(id).is_ok())
                    .unwrap_or("A")
                    .to_ascii_uppercase();
                Block::Wheel(builder.wheel(id, title, at), name)
            }
            "aspects" => {
                lines.next();
                if !chart_seen {
                    line.error(first.column, "expected 'chart'");
                    chart_seen = true;
                }
                opening = Some("aspects");
                site.value = line.argument(first);
                let before = line.diagnostics.len();
                let mut right = None;
                if let Some(t) = line.next_token() {
                    if t.text.eq_ignore_ascii_case("and") {
                        site.last = line.argument(t);
                        right = Some(site.last.text);
                        line.finish("aspects")
                    } else {
                        line.trailing(t, "aspects")
                    }
                }
                Block::Layer(if line.diagnostics.len() == before {
                    builder.layer(site.value.text, right, at)
                } else {
                    builder.incomplete_layer(site.value.text, right, at)
                })
            }
            "end" => {
                lines.next();
                line.error(first.column, "unexpected 'end'");
                line.finish("end");
                continue;
            }
            _ if closed => Block::Closed,
            _ => {
                line.error(first.column, "expected 'chart'");
                chart_seen = true;
                Block::Wheel(builder.unnamed_record(at), "A".into())
            }
        };
        closed = !matches!(block, Block::Settings(_));
        while let Some(&(j, src)) = lines.peek() {
            let mut line = Line::new(j + 1, src, &mut diagnostics);
            let Some(t) = line.next_token() else {
                lines.next();
                continue;
            };
            let k = t.text.to_ascii_lowercase();
            if matches!(k.as_str(), "chart" | "natal" | "settings" | "aspects") {
                break;
            }
            lines.next();
            if k == "end" {
                let ends = opening.take().is_some();
                if !ends {
                    line.error(t.column, "unexpected 'end'")
                }
                line.finish("end");
                if ends {
                    break;
                }
                continue;
            }
            let at = Origin(j + 1);
            let site = remember(&mut sites, at, t);
            match &mut block {
                Block::Wheel(w, name) => {
                    if matches!(k.as_str(), "asc" | "h1") {
                        // A misplaced operator can stop parsing before a declaration reaches the builder.
                        asc_tokens.push(Origin(i + 1))
                    }
                    line.item(site, &k, w, name, i == j)
                }
                Block::Layer(l) => line.layer_item(site, &k, l, &mut manual),
                Block::Settings(b) => line.setting(site, &k, b),
                Block::Closed => line.error(t.column, format!("unexpected '{}'", t.text)),
            }
        }
        if let Some(kind) = opening {
            delayed.push(Diagnostic::new(
                i + 1,
                first.column,
                format!("expected 'end' for '{kind}'"),
            ))
        }
    }
    if !chart_seen {
        let mut tail = source.split('\n');
        let last = tail.next_back().unwrap_or_default();
        diagnostics.push(Diagnostic::new(
            tail.count() + 1,
            last.chars().count() + 1,
            "expected 'chart'",
        ))
    }
    let mut chart = match builder.build() {
        Ok(c) => c,
        Err(errors) => {
            diagnostics::merge(&mut diagnostics, delayed, errors, &sites, &asc_tokens);
            diagnostics.sort_by_key(|e| (e.line, e.column));
            return Err(diagnostics);
        }
    };
    diagnostics.extend(delayed);
    if !diagnostics.is_empty() {
        diagnostics.sort_by_key(|e| (e.line, e.column));
        return Err(diagnostics);
    }
    for aspect in chart
        .layers
        .iter_mut()
        .flat_map(|l| &mut l.lines)
        .chain(&mut chart.aspects)
    {
        aspect.line = manual.get(aspect.id).copied().unwrap_or_default();
    }
    Ok(chart)
}

fn remember<'a, 'b>(
    sites: &'b mut BTreeMap<usize, Site<'a>>,
    at: Origin,
    first: Token<'a>,
) -> &'b mut Site<'a> {
    sites.entry(at.0).or_insert_with(|| Site {
        first,
        ..Site::default()
    })
}

#[derive(Clone, Copy, Default)]
struct Token<'a> {
    text: &'a str,
    column: usize,
}

impl Token<'_> {
    fn end_column(self) -> usize {
        self.column + self.text.chars().count()
    }
}

struct Line<'a, 'd> {
    number: usize,
    column: usize,
    rest: &'a str,
    diagnostics: &'d mut Vec<Diagnostic>,
}

impl<'a, 'd> Line<'a, 'd> {
    fn advance(&mut self, bytes: usize) {
        self.column += self.rest[..bytes].chars().count();
        self.rest = &self.rest[bytes..];
    }

    fn skip_spaces(&mut self) {
        self.advance(self.rest.len() - self.rest.trim_start_matches([' ', '\t']).len());
    }

    fn next_token(&mut self) -> Option<Token<'a>> {
        self.skip_spaces();
        let end = self
            .rest
            .bytes()
            .enumerate()
            .find_map(|(i, b)| {
                (matches!(b, b' ' | b'\t')
                    || (b == b'%' && self.rest.as_bytes().get(i + 1) == Some(&b'%')))
                .then_some(i)
            })
            .unwrap_or(self.rest.len());
        if end == 0 {
            return None;
        }
        let token = Token {
            text: &self.rest[..end],
            column: self.column,
        };
        self.advance(end);
        Some(token)
    }

    fn error(&mut self, column: usize, message: impl Into<String>) {
        self.diagnostics
            .push(Diagnostic::new(self.number, column, message));
    }

    fn trailing(&mut self, token: Token<'_>, context: &str) {
        self.error(
            token.column,
            format!("unexpected '{}' after {context}", token.text),
        );
    }

    fn new(number: usize, rest: &'a str, diagnostics: &'d mut Vec<Diagnostic>) -> Self {
        Self {
            number,
            rest,
            diagnostics,
            column: 1,
        }
    }

    fn finish(&mut self, context: &str) {
        if let Some(t) = self.next_token() {
            self.trailing(t, context);
        }
    }

    fn argument(&mut self, key: Token<'a>) -> Token<'a> {
        self.next_token().unwrap_or(Token {
            text: "",
            column: key.end_column(),
        })
    }

    fn quoted(&mut self, context: &str) -> Option<String> {
        self.skip_spaces();
        let quoted = self.rest.strip_prefix('"')?;
        let Some((text, rest)) = quoted.split_once('"') else {
            self.error(self.column, format!("unterminated {context}"));
            self.advance(self.rest.len());
            return None;
        };
        let column = self.column;
        self.advance(self.rest.len() - rest.len());
        if let Some((prefix, _)) = text.split_once('\r') {
            self.error(
                column + 1 + prefix.chars().count(),
                "line break in quoted text",
            );
            return None;
        }
        if !rest.is_empty() && !rest.starts_with([' ', '\t']) && !rest.starts_with("%%") {
            if let Some(t) = self.next_token() {
                self.trailing(t, context);
            }
        }
        Some(text.into())
    }

    fn required_text(&mut self, key: Token<'a>) -> Option<String> {
        self.skip_spaces();
        if !self.rest.starts_with('"') {
            let t = self.argument(key);
            self.error(t.column, "expected quoted text");
            return None;
        }
        let context = key.text.to_ascii_lowercase();
        let text = self.quoted(&context);
        self.finish(&context);
        text
    }
}

fn ascii_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}
