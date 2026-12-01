//! Sanitising the HTML and SVG that notebook outputs carry.
//!
//! An output's HTML was made by whatever code ran in the notebook, which may
//! be someone else's library or notebook, so it is treated as untrusted:
//! everything not on one allow-list is dropped. The list keeps what static
//! outputs need (tables such as the data frames of pandas, text formatting, lists,
//! links, images and the SVG drawing elements) and nothing that runs script,
//! loads a frame, submits a form, styles the page or names elements.
//!
//! SVG elements keep a `style` attribute holding only SVG presentation
//! properties ([`SVG_STYLE_PROPERTIES`]: fills, strokes, opacity, fonts and
//! text alignment) with plain values, since plotting libraries such as
//! matplotlib give an SVG's colours that way: without them the figure's
//! background fills black and its lines lose their colour. Each declaration
//! is checked on its own and dropped unless its property is on that list
//! and its value is plain (see [`plain_svg_value`]: no `url(...)` or other
//! function but colours and transforms, no escapes, comments, `@` rules,
//! colons or braces), and ammonia's own style filter then parses what is
//! left with the same property list.
//!
//! What is deliberately left out, and why:
//!
//! - `style` attributes on HTML elements, any style property not on the SVG
//!   list, and `<style>` elements: CSS can overlay the page, exfiltrate
//!   through `url()` and hide text. The contents of `<style>` and `<script>`
//!   are dropped with them.
//! - HTML `<title>` elements, with their text (an output that is a whole
//!   HTML document has one); `<title>` is kept only inside an SVG, where it
//!   is the drawing's accessible name.
//! - `id` and `name`: they can clobber globals of the pages they land in
//!   (the admin's scripts look elements up by id). Without ids, SVG
//!   `<use>`, gradients, clip paths and markers have nothing to point at,
//!   so those elements are left out too.
//! - `target`: links open in the same tab, and every link gets
//!   `rel="noopener noreferrer"`.
//! - `srcset`, `xlink:href`, `href` on anything but `<a>`, and any
//!   presentation attribute holding `url(...)`: each can load a resource
//!   from elsewhere.
//!
//! Elements not on the list are removed but their text is kept, as escaped
//! text, so `<iframe src=...>` becomes nothing and `<form>`'s labels stay
//! readable. Comments are removed.

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::OnceLock;

use ammonia::{Builder, Url, UrlRelative};

/// The HTML elements an output may keep.
const HTML_TAGS: &[&str] = &[
    // Tables.
    "table",
    "caption",
    "colgroup",
    "col",
    "thead",
    "tbody",
    "tfoot",
    "tr",
    "th",
    "td",
    // Blocks.
    "div",
    "p",
    "pre",
    "blockquote",
    "hr",
    "br",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "figure",
    "figcaption",
    "details",
    "summary",
    // Lists.
    "ul",
    "ol",
    "li",
    "dl",
    "dt",
    "dd",
    // Inline formatting.
    "span",
    "a",
    "img",
    "b",
    "strong",
    "i",
    "em",
    "u",
    "s",
    "del",
    "ins",
    "mark",
    "small",
    "sub",
    "sup",
    "code",
    "kbd",
    "samp",
    "var",
    "abbr",
    "q",
    "cite",
];

/// The SVG elements an output may keep: shapes, text and grouping. Names
/// are as the HTML parser gives them (case-adjusted for SVG).
const SVG_TAGS: &[&str] = &[
    "svg", "g", "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "text",
    "tspan", "title", "desc",
];

/// Attributes any kept element may have.
const GENERIC_ATTRIBUTES: &[&str] = &["class", "title", "lang", "dir"];

/// Attributes particular elements may have, besides the generic ones.
const ELEMENT_ATTRIBUTES: &[(&str, &[&str])] = &[
    ("a", &["href"]),
    ("img", &["src", "alt", "width", "height"]),
    ("table", &["border"]),
    ("td", &["colspan", "rowspan"]),
    ("th", &["colspan", "rowspan", "scope"]),
    ("col", &["span"]),
    ("colgroup", &["span"]),
    ("ol", &["start", "reversed", "type"]),
    ("li", &["value"]),
    ("details", &["open"]),
];

/// SVG geometry and presentation attributes, allowed on every SVG element
/// of [`SVG_TAGS`]. Names are as the HTML parser gives them
/// (case-adjusted, such as `viewBox`).
const SVG_ATTRIBUTES: &[&str] = &[
    "viewBox",
    "preserveAspectRatio",
    "width",
    "height",
    "x",
    "y",
    "x1",
    "y1",
    "x2",
    "y2",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "dx",
    "dy",
    "d",
    "points",
    "transform",
    "fill",
    "fill-opacity",
    "fill-rule",
    "stroke",
    "stroke-width",
    "stroke-opacity",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-miterlimit",
    "opacity",
    "font-family",
    "font-size",
    "font-weight",
    "font-style",
    "text-anchor",
    "dominant-baseline",
    "alignment-baseline",
    "style",
];

/// The CSS properties an SVG element's `style` may set: presentation only,
/// nothing that positions, sizes or shows the element outside its drawing.
const SVG_STYLE_PROPERTIES: &[&str] = &[
    "fill",
    "fill-opacity",
    "fill-rule",
    "stroke",
    "stroke-width",
    "stroke-opacity",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-miterlimit",
    "opacity",
    "font",
    "font-family",
    "font-size",
    "font-weight",
    "font-style",
    "text-anchor",
    "dominant-baseline",
    "visibility",
    "clip-rule",
];

/// Text that no `style` value may contain, whatever else it passes: the
/// ways CSS loads or runs something.
const STYLE_FORBIDDEN: &[&str] = &["url(", "expression", "@import", "\\", "javascript:"];

/// The URL schemes links and images may use, besides relative addresses.
/// `data:` is allowed by the scheme check and then narrowed to PNG and JPEG
/// images in `<img src>` (see [`keep_attribute`]).
const URL_SCHEMES: &[&str] = &["http", "https", "mailto", "data"];

/// Elements removed together with their content, not just unwrapped.
const DROPPED_WITH_CONTENT: &[&str] = &["script", "style"];

/// The `data:` addresses an `<img>` may have.
const DATA_IMAGES: &[&str] = &["data:image/png;base64,", "data:image/jpeg;base64,"];

/// Sanitises the HTML or SVG of a notebook output, keeping only the
/// allow-list of this module. Used for every `text/html`, `image/svg+xml`
/// and `text/markdown` output, on the site and in the admin; never for
/// Markdown cells.
#[must_use]
pub fn sanitize(html: &str) -> String {
    without_html_titles(&builder().clean(html).to_string())
}

/// Ammonia's output without its HTML `<title>` elements and their text.
/// Ammonia's lists go by element name alone, and `<title>` is allowed for
/// SVG, so the HTML ones are taken out of what it wrote: well-formed markup
/// in which text never holds a raw `<` and attribute values are always in
/// double quotes, so tags can be told apart from text by scanning. A
/// `<title>` outside every `<svg>` is an HTML one, which holds only text.
fn without_html_titles(clean: &str) -> String {
    if !clean.contains("<title") {
        return clean.to_owned();
    }
    let mut out = String::with_capacity(clean.len());
    let mut depth = 0_usize;
    let mut rest = clean;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        rest = &rest[open..];
        let end = tag_end(rest);
        let tag = &rest[..end];
        let name: String = tag[1..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '/')
            .collect();
        match name.as_str() {
            "svg" => depth += 1,
            "/svg" => depth = depth.saturating_sub(1),
            "title" if depth == 0 => {
                // Text up to the closing tag, which an HTML title holds.
                let close = rest
                    .find("</title>")
                    .map_or(rest.len(), |at| at + "</title>".len());
                rest = &rest[close..];
                continue;
            }
            _ => {}
        }
        out.push_str(tag);
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// The length of the tag `text` starts with, up to and including its `>`,
/// skipping `>` inside double-quoted attribute values.
fn tag_end(text: &str) -> usize {
    let mut quoted = false;
    for (at, c) in text.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '>' if !quoted => return at + 1,
            _ => {}
        }
    }
    text.len()
}

fn builder() -> &'static Builder<'static> {
    static BUILDER: OnceLock<Builder<'static>> = OnceLock::new();
    BUILDER.get_or_init(|| {
        let mut builder = Builder::empty();
        let tags: HashSet<&str> = HTML_TAGS.iter().chain(SVG_TAGS).copied().collect();
        let mut tag_attributes = std::collections::HashMap::new();
        for (tag, attributes) in ELEMENT_ATTRIBUTES {
            tag_attributes.insert(*tag, attributes.iter().copied().collect::<HashSet<_>>());
        }
        for tag in SVG_TAGS {
            tag_attributes
                .entry(*tag)
                .or_insert_with(HashSet::new)
                .extend(SVG_ATTRIBUTES.iter().copied());
        }
        builder
            .tags(tags)
            .clean_content_tags(DROPPED_WITH_CONTENT.iter().copied().collect())
            .generic_attributes(GENERIC_ATTRIBUTES.iter().copied().collect())
            .tag_attributes(tag_attributes)
            .url_schemes(URL_SCHEMES.iter().copied().collect())
            .url_relative(UrlRelative::PassThrough)
            .link_rel(Some("noopener noreferrer"))
            .strip_comments(true)
            .filter_style_properties(SVG_STYLE_PROPERTIES.iter().copied().collect())
            .attribute_filter(keep_attribute);
        builder
    })
}

/// The CSS functions an SVG presentation attribute may call: colours and
/// transforms. Anything else, such as `url(...)`, could load a resource.
const SVG_FUNCTIONS: &[&str] = &[
    "rgb",
    "rgba",
    "hsl",
    "hsla",
    "matrix",
    "translate",
    "scale",
    "rotate",
    "skewx",
    "skewy",
];

/// The last check on each attribute that passed the lists: a `data:`
/// address only as a PNG or JPEG `<img src>`, SVG presentation values only
/// as plain values (see [`plain_svg_value`]), and an SVG `style` only with
/// the declarations [`svg_style`] keeps.
fn keep_attribute<'a>(element: &str, attribute: &str, value: &'a str) -> Option<Cow<'a, str>> {
    if attribute == "style" {
        return svg_style(value).map(Cow::Owned);
    }
    if matches!(attribute, "href" | "src") {
        let data = Url::parse(value)
            .ok()
            .filter(|url| url.scheme() == "data")
            .map(|url| url.as_str().to_ascii_lowercase());
        return match data {
            None => Some(Cow::Borrowed(value)),
            Some(url) => (element == "img"
                && attribute == "src"
                && DATA_IMAGES.iter().any(|prefix| url.starts_with(prefix)))
            .then_some(Cow::Borrowed(value)),
        };
    }
    if SVG_ATTRIBUTES.contains(&attribute) && !plain_svg_value(value) {
        return None;
    }
    Some(Cow::Borrowed(value))
}

/// The declarations of an SVG element's `style` that may stay, written as
/// `property:value` joined by `;`: those whose property is one of
/// [`SVG_STYLE_PROPERTIES`] and whose value is plain, has its quotes
/// paired and holds nothing of [`STYLE_FORBIDDEN`]. `None` when none may.
fn svg_style(style: &str) -> Option<String> {
    let kept: Vec<String> = declarations(style)
        .into_iter()
        .filter_map(|declaration| {
            let (property, value) = declaration.split_once(':')?;
            let property = property.trim().to_ascii_lowercase();
            let value = value.trim();
            let lower = value.to_ascii_lowercase();
            let paired =
                value.matches('"').count() % 2 == 0 && value.matches('\'').count() % 2 == 0;
            (SVG_STYLE_PROPERTIES.contains(&property.as_str())
                && !value.is_empty()
                && paired
                && plain_svg_value(value)
                && !STYLE_FORBIDDEN.iter().any(|bad| lower.contains(bad)))
            .then(|| format!("{property}:{value}"))
        })
        .collect();
    (!kept.is_empty()).then(|| kept.join(";"))
}

/// A `style` value split into declarations at each `;` outside quotes.
fn declarations(style: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut quote = None;
    let mut start = 0;
    for (at, c) in style.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(open), c) if c == open => quote = None,
            (None, ';') => {
                out.push(&style[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    out.push(&style[start..]);
    out
}

/// Whether an SVG presentation or geometry value is plain: letters, digits,
/// spaces and `#%.,+-_`, with parentheses only after one of
/// [`SVG_FUNCTIONS`], and no CSS escapes.
fn plain_svg_value(value: &str) -> bool {
    let allowed = |c: char| {
        c.is_ascii_alphanumeric()
            || c.is_ascii_whitespace()
            || matches!(
                c,
                '#' | '%' | '.' | ',' | '+' | '-' | '_' | '(' | ')' | '\'' | '"'
            )
    };
    if !value.chars().all(allowed) {
        return false;
    }
    let mut rest = value;
    while let Some(open) = rest.find('(') {
        let name = rest[..open]
            .rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !SVG_FUNCTIONS.contains(&name.as_str()) {
            return false;
        }
        rest = &rest[open + 1..];
    }
    true
}
