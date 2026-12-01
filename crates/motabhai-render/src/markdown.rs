//! Markdown to HTML, with highlighted code and resolved links.

use std::fmt::Write as _;
use std::sync::OnceLock;

use pulldown_cmark::{CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd};
use syntect::easy::ScopeRangeIterator;
use syntect::highlighting::{Color, FontStyle, Highlighter, Style, Theme, ThemeSet};
use syntect::parsing::{ParseState, ScopeStack, SyntaxReference, SyntaxSet};
use syntect::util::LinesWithEndings;

/// The themes for highlighted code in a light and in a dark colour scheme.
/// Each colour is inlined as `light-dark(light, dark)`, so highlighted code
/// needs no stylesheet and follows the page's `color-scheme`.
const LIGHT_THEME: &str = "InspiredGitHub";
const DARK_THEME: &str = "base16-ocean.dark";

/// Renders Markdown to HTML. `resolve` rewrites every link and image target.
pub(crate) fn to_html(source: &str, resolve: &dyn Fn(&str) -> String) -> String {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS;
    let mut events = Vec::new();
    // The language and text of the fenced code block being read, if any.
    let mut code: Option<(String, String)> = None;
    for event in Parser::new_ext(source, options) {
        match event {
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                title,
                id,
            }) => events.push(Event::Start(Tag::Link {
                link_type,
                dest_url: resolve(&dest_url).into(),
                title,
                id,
            })),
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                title,
                id,
            }) => events.push(Event::Start(Tag::Image {
                link_type,
                dest_url: resolve(&dest_url).into(),
                title,
                id,
            })),
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(ref info)))
                if highlightable(info).is_some() =>
            {
                code = Some((info.to_string(), String::new()));
            }
            Event::Text(ref text) if code.is_some() => {
                if let Some((_, buffer)) = &mut code {
                    buffer.push_str(text);
                }
            }
            Event::End(TagEnd::CodeBlock) if code.is_some() => {
                let (info, text) = code.take().unwrap_or_default();
                events.push(Event::Html(CowStr::from(highlight(&info, &text))));
            }
            other => events.push(other),
        }
    }
    let mut html = String::with_capacity(source.len() * 3 / 2);
    pulldown_cmark::html::push_html(&mut html, events.into_iter());
    html
}

/// The language named by a fence's info string, such as `rust` in
/// ` ```rust,ignore `, if it is one syntect knows.
fn highlightable(info: &str) -> Option<&'static syntect::parsing::SyntaxReference> {
    let token = info.split([' ', ',', '{']).next().unwrap_or_default();
    if token.is_empty() {
        return None;
    }
    syntaxes().find_syntax_by_token(token)
}

fn highlight(info: &str, code: &str) -> String {
    let syntax = highlightable(info).unwrap_or_else(|| syntaxes().find_syntax_plain_text());
    highlighted_html(code, syntax).unwrap_or_else(|_| {
        format!(
            "<pre><code>{}</code></pre>",
            crate::filters::escape_html(code)
        )
    })
}

/// Highlights a block of `code` in `language` (a name or file extension
/// syntect knows, such as `python`), or as plain text when it is unknown
/// or `None`, the same way fenced code blocks are highlighted.
pub(crate) fn highlight_code(language: Option<&str>, code: &str) -> String {
    let syntax = language
        .filter(|name| !name.is_empty())
        .and_then(|name| {
            syntaxes()
                .find_syntax_by_token(name)
                .or_else(|| syntaxes().find_syntax_by_name(name))
        })
        .unwrap_or_else(|| syntaxes().find_syntax_plain_text());
    highlighted_html(code, syntax).unwrap_or_else(|_| {
        format!(
            "<pre><code>{}</code></pre>",
            crate::filters::escape_html(code)
        )
    })
}

/// Highlights `code` once, styling every token with both themes.
fn highlighted_html(code: &str, syntax: &SyntaxReference) -> Result<String, syntect::Error> {
    let (light, dark) = themes();
    let (light_hl, dark_hl) = (Highlighter::new(light), Highlighter::new(dark));
    let background = |theme: &Theme| theme.settings.background.unwrap_or(Color::WHITE);
    let foreground = |theme: &Theme| theme.settings.foreground.unwrap_or(Color::BLACK);
    let mut html = format!(
        "<pre style=\"background-color:{bg};background-color:light-dark({bg},{dark_bg});\
         color:{fg};color:light-dark({fg},{dark_fg});\">\n",
        bg = hex(background(light)),
        dark_bg = hex(background(dark)),
        fg = hex(foreground(light)),
        dark_fg = hex(foreground(dark)),
    );
    let mut state = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    // The text waiting to be written, and its light and dark styles.
    let mut pending: Option<(Style, Style, String)> = None;
    for line in LinesWithEndings::from(code) {
        let ops = state.parse_line(line, syntaxes())?;
        for (range, op) in ScopeRangeIterator::new(&ops, line) {
            let text = &line[range];
            stack.apply(op)?;
            if text.is_empty() {
                continue;
            }
            let styles = (
                light_hl.style_for_stack(stack.as_slice()),
                dark_hl.style_for_stack(stack.as_slice()),
            );
            match &mut pending {
                // Whitespace shows no colour, so it joins the run before it.
                Some((l, d, buffer)) if (*l, *d) == styles || text.trim().is_empty() => {
                    buffer.push_str(text);
                }
                _ => {
                    if let Some(token) = pending.take() {
                        push_span(&mut html, token);
                    }
                    pending = Some((styles.0, styles.1, text.to_owned()));
                }
            }
        }
    }
    if let Some(token) = pending {
        push_span(&mut html, token);
    }
    html.push_str("</pre>\n");
    Ok(html)
}

/// Writes one run of text with its colour for each scheme. Weight, slant
/// and underline come from the light theme, as CSS cannot switch them by
/// scheme without a stylesheet.
fn push_span(html: &mut String, (light, dark, text): (Style, Style, String)) {
    html.push_str("<span style=\"");
    let font = light.font_style;
    if font.contains(FontStyle::BOLD) {
        html.push_str("font-weight:bold;");
    }
    if font.contains(FontStyle::ITALIC) {
        html.push_str("font-style:italic;");
    }
    if font.contains(FontStyle::UNDERLINE) {
        html.push_str("text-decoration:underline;");
    }
    let _ = write!(
        html,
        "color:light-dark({},{});\">",
        hex(light.foreground),
        hex(dark.foreground)
    );
    html.push_str(&crate::filters::escape_html(&text));
    html.push_str("</span>");
}

fn hex(color: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b)
}

fn syntaxes() -> &'static SyntaxSet {
    static SYNTAXES: OnceLock<SyntaxSet> = OnceLock::new();
    SYNTAXES.get_or_init(SyntaxSet::load_defaults_newlines)
}

/// The light and the dark theme.
fn themes() -> &'static (Theme, Theme) {
    static THEMES: OnceLock<(Theme, Theme)> = OnceLock::new();
    THEMES.get_or_init(|| {
        let mut themes = ThemeSet::load_defaults().themes;
        (
            themes.remove(LIGHT_THEME).unwrap_or_default(),
            themes.remove(DARK_THEME).unwrap_or_default(),
        )
    })
}
