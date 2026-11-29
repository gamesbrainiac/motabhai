//! Markdown to HTML, with highlighted code and resolved links.

use std::sync::OnceLock;

use pulldown_cmark::{CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd};
use syntect::highlighting::{Theme, ThemeSet};
use syntect::parsing::SyntaxSet;

/// The theme for highlighted code. Its colours are inlined, so highlighted
/// code needs no stylesheet.
const THEME: &str = "InspiredGitHub";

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
    syntect::html::highlighted_html_for_string(code, syntaxes(), syntax, theme()).unwrap_or_else(
        |_| {
            format!(
                "<pre><code>{}</code></pre>",
                crate::filters::escape_html(code)
            )
        },
    )
}

fn syntaxes() -> &'static SyntaxSet {
    static SYNTAXES: OnceLock<SyntaxSet> = OnceLock::new();
    SYNTAXES.get_or_init(SyntaxSet::load_defaults_newlines)
}

fn theme() -> &'static Theme {
    static THEME_CELL: OnceLock<Theme> = OnceLock::new();
    THEME_CELL.get_or_init(|| {
        let mut themes = ThemeSet::load_defaults().themes;
        themes.remove(THEME).unwrap_or_default()
    })
}
