//! Notebook posts as HTML: Markdown cells as Markdown, code cells as
//! highlighted code followed by their stored outputs.
//!
//! [`render`] renders a whole notebook as the site publishes it. Each
//! published cell is one element:
//!
//! ```html
//! <div class="nb-cell nb-markdown">…</div>
//! <div class="nb-cell nb-code"><div class="nb-input"><pre …>…</pre></div><div class="nb-output">…</div></div>
//! ```
//!
//! An output's element also has the class `nb-stderr` for standard error
//! and `nb-error` for an exception's traceback. Raw cells, cells tagged
//! `hide-cell`, the code of cells tagged `hide-input`, the outputs of cells
//! tagged `hide-output`, and code cells with neither code nor outputs are
//! left out. Execution counts are not shown.
//!
//! # Outputs
//!
//! Stream output (adjacent streams of the same name joined) and tracebacks
//! are preformatted text with terminal colour codes removed. A rich output
//! publishes the first of `text/html`, `image/png`, `image/jpeg`,
//! `image/svg+xml`, `text/markdown` and `text/plain` it has, and nothing
//! when it has none of them. Raster images come before SVG because a
//! plotting library's SVG can need what the sanitiser takes out (`<use>`
//! and ids for glyphs, clip paths), while its PNG shows the figure as
//! drawn. HTML, SVG and the HTML made from Markdown outputs go
//! through [`sanitize`]; Markdown cells do not, being the author's own
//! writing.
//!
//! # Files
//!
//! PNG and JPEG outputs, and the images attached to Markdown cells, are not
//! embedded: each is returned in [`Rendered::files`] as a file named
//! `nb-<16 hex digits>.png` (or `.jpg`, `.gif`, `.webp` for attachments),
//! the digits being the start of the BLAKE3 hash of its bytes, and the HTML
//! refers to it by `<img src="…">`. What the `src` is comes from
//! [`Context::with_images`]: by default the bare file name, which resolves
//! when the files are written beside the page. [`is_file_name`] tells such
//! a name from anything else.
//!
//! # Where each entry point is used
//!
//! - A page: the body of a notebook record prints [`render`]'s HTML, with
//!   links resolved as in Markdown fields and images at
//!   `<base path><record URL>nb-….png`; the files are collected in
//!   [`crate::Rendered::files`] by their path in the output directory, for
//!   the build to write beside the page. Feeds do the same with absolute
//!   URLs.
//! - The admin: [`render_outputs`] for the outputs under a code cell (tags
//!   do not apply there), with [`Context::with_images`] pointing images at
//!   an endpoint that answers a name from [`files`].
//! - One output at a time, as an output arrives: [`render_output`].

use std::fmt::{self, Write as _};

use base64::Engine as _;
use motabhai_core::Record;
use motabhai_core::notebook::{Cell, CellKind, Notebook};
use percent_encoding::percent_decode_str;
use serde_json::{Map, Value};

use crate::context::Ctx;
use crate::filters::escape_html as escape;
pub use crate::notebook_sanitize::sanitize;
use crate::{links, markdown};

/// The tag that leaves a cell out.
pub const HIDE_CELL: &str = "hide-cell";
/// The tag that leaves out a code cell's code but keeps its outputs.
pub const HIDE_INPUT: &str = "hide-input";
/// The tag that leaves out a code cell's outputs but keeps its code.
pub const HIDE_OUTPUT: &str = "hide-output";

/// The MIME types a rich output may publish, best first.
const PREFERRED: &[&str] = &[
    "text/html",
    "image/png",
    "image/jpeg",
    "image/svg+xml",
    "text/markdown",
    "text/plain",
];

/// The image types published as files, with their file extensions. Outputs
/// use the first two; attachments may be any of them.
const IMAGE_FILES: &[(&str, &str)] = &[
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/gif", "gif"),
    ("image/webp", "webp"),
];

/// What rendering a notebook, a cell's outputs or one output made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Rendered {
    /// The HTML.
    pub html: String,
    /// The image files the HTML refers to, as (file name, bytes), each
    /// once, in the order they are first referred to. Names are as
    /// [`is_file_name`] describes.
    pub files: Vec<(String, Vec<u8>)>,
}

impl Rendered {
    fn add_file(&mut self, name: String, bytes: Vec<u8>) {
        if !self.files.iter().any(|(known, _)| *known == name) {
            self.files.push((name, bytes));
        }
    }
}

/// How the addresses in a rendered notebook are made.
///
/// Both default to leaving their input as it is: link targets as written,
/// and images as their bare file names.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    links: &'a dyn Fn(&str) -> String,
    images: &'a dyn Fn(&str) -> String,
}

impl Default for Context<'_> {
    fn default() -> Self {
        Self {
            links: &as_written,
            images: &as_written,
        }
    }
}

impl fmt::Debug for Context<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Context").finish_non_exhaustive()
    }
}

fn as_written(text: &str) -> String {
    text.to_owned()
}

impl<'a> Context<'a> {
    /// A context that leaves link targets as written and refers to images by
    /// their bare file names.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Resolves every link and image target in Markdown (cells and
    /// `text/markdown` outputs) with `links`, as a Markdown field's are.
    /// `attachment:` targets are not passed to it.
    #[must_use]
    pub fn with_links(mut self, links: &'a dyn Fn(&str) -> String) -> Self {
        self.links = links;
        self
    }

    /// Makes the `src` of each image file from its name (see
    /// [`is_file_name`]) with `images`, such as the URL of the page's
    /// directory followed by the name.
    #[must_use]
    pub fn with_images(mut self, images: &'a dyn Fn(&str) -> String) -> Self {
        self.images = images;
        self
    }
}

/// Renders a notebook as the site publishes it: every cell but raw ones,
/// with the cell tags applied.
#[must_use]
pub fn render(notebook: &Notebook, context: &Context<'_>) -> Rendered {
    let language = notebook.language();
    let mut out = Rendered::default();
    for cell in notebook.cells() {
        if cell.has_tag(HIDE_CELL) {
            continue;
        }
        match cell.kind() {
            CellKind::Markdown => markdown_cell(&mut out, cell, context),
            CellKind::Code => code_cell(&mut out, cell, language, context),
            CellKind::Raw => {}
        }
    }
    out
}

/// Renders the stored outputs of a code cell, each in its
/// `<div class="nb-output">`, without the cell's code and ignoring its
/// tags. This is what the admin shows under a cell.
#[must_use]
pub fn render_outputs(cell: &Cell<'_>, context: &Context<'_>) -> Rendered {
    let mut out = Rendered::default();
    outputs(&mut out, cell.outputs_json(), context);
    out
}

/// Renders one output as stored in a notebook (an nbformat output object),
/// in its `<div class="nb-output">`. Nothing for an output with nothing to
/// publish.
#[must_use]
pub fn render_output(output: &Value, context: &Context<'_>) -> Rendered {
    render_outputs_json(std::slice::from_ref(output), context)
}

/// Renders a list of outputs as stored in a notebook, joining adjacent
/// streams of the same name as [`render_outputs`] does.
#[must_use]
pub fn render_outputs_json(list: &[Value], context: &Context<'_>) -> Rendered {
    let mut out = Rendered::default();
    outputs(&mut out, list, context);
    out
}

/// Every image file a rendering of the notebook may refer to (PNG and JPEG
/// outputs and Markdown cell attachments), whatever its cells' tags, as
/// [`Rendered::files`] has them. It is a superset of what [`render`] and
/// [`render_outputs`] return, without rendering anything, for serving an
/// image by name from somewhere other than the page, such as the admin
/// (check the name with [`is_file_name`] first).
#[must_use]
pub fn files(notebook: &Notebook) -> Vec<(String, Vec<u8>)> {
    let mut out = Rendered::default();
    for cell in notebook.cells() {
        if let Some(attachments) = cell.attachments() {
            for name in attachments.keys() {
                if let Some((file, bytes)) = attachment_file(attachments, name) {
                    out.add_file(file, bytes);
                }
            }
        }
        for output in cell.outputs_json() {
            if let Some(data) = output.get("data").and_then(Value::as_object)
                && let Some((name, bytes, _)) = ["image/png", "image/jpeg"]
                    .iter()
                    .find_map(|mime| image_file(data, mime))
            {
                out.add_file(name, bytes);
            }
        }
    }
    out.files
}

/// Whether `name` is the name of a notebook image file: `nb-`, 16
/// lowercase hexadecimal digits, and `.png`, `.jpg`, `.gif` or `.webp`.
#[must_use]
pub fn is_file_name(name: &str) -> bool {
    let Some((stem, extension)) = name.split_once('.') else {
        return false;
    };
    let Some(hash) = stem.strip_prefix("nb-") else {
        return false;
    };
    hash.len() == 16
        && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        && IMAGE_FILES.iter().any(|(_, ext)| *ext == extension)
}

fn markdown_cell(out: &mut Rendered, cell: Cell<'_>, context: &Context<'_>) {
    let rendered = render_markdown(&cell.source(), cell.attachments(), context);
    out.html.push_str(&rendered.html);
    for (name, bytes) in rendered.files {
        out.add_file(name, bytes);
    }
}

/// Renders the text of one Markdown cell as the site publishes it, with
/// the cell's `attachments` (file names mapped to objects of MIME types
/// and base64 data) for its `attachment:` images. Text that is blank
/// renders as nothing. The HTML is not sanitised: Markdown may hold HTML.
#[must_use]
pub fn render_markdown(
    source: &str,
    attachments: Option<&Map<String, Value>>,
    context: &Context<'_>,
) -> Rendered {
    let mut out = Rendered::default();
    if source.trim().is_empty() {
        return out;
    }
    // `markdown::to_html` takes a `Fn`, so the attachments it meets are
    // collected through a `RefCell`.
    let files = std::cell::RefCell::new(Vec::new());
    let html = markdown::to_html(source, &|target| {
        let Some(name) = target.strip_prefix("attachment:") else {
            return (context.links)(target);
        };
        let found = attachments.and_then(|attachments| {
            attachment_file(attachments, name).or_else(|| {
                let decoded = percent_decode_str(name).decode_utf8_lossy();
                attachment_file(attachments, &decoded)
            })
        });
        match found {
            Some((file, bytes)) => {
                let src = (context.images)(&file);
                files.borrow_mut().push((file, bytes));
                src
            }
            None => target.to_owned(),
        }
    });
    for (name, bytes) in files.into_inner() {
        out.add_file(name, bytes);
    }
    out.html.push_str("<div class=\"nb-cell nb-markdown\">");
    out.html.push_str(&html);
    out.html.push_str("</div>\n");
    out
}

fn code_cell(out: &mut Rendered, cell: Cell<'_>, language: Option<&str>, context: &Context<'_>) {
    let source = cell.source();
    let mut inner = Rendered::default();
    if !cell.has_tag(HIDE_INPUT) && !source.trim().is_empty() {
        inner.html.push_str("<div class=\"nb-input\">");
        inner
            .html
            .push_str(&markdown::highlight_code(language, &source));
        inner.html.push_str("</div>");
    }
    if !cell.has_tag(HIDE_OUTPUT) {
        outputs(&mut inner, cell.outputs_json(), context);
    }
    if inner.html.is_empty() {
        return;
    }
    out.html.push_str("<div class=\"nb-cell nb-code\">");
    out.html.push_str(&inner.html);
    out.html.push_str("</div>\n");
    for (name, bytes) in inner.files {
        out.add_file(name, bytes);
    }
}

/// Renders a list of outputs, joining adjacent streams of the same name.
fn outputs(out: &mut Rendered, list: &[Value], context: &Context<'_>) {
    // The stream being collected: its name and text so far.
    let mut stream: Option<(&str, String)> = None;
    for output in list {
        let kind = output.get("output_type").and_then(Value::as_str);
        if kind == Some("stream") {
            let name = output
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("stdout");
            let text = output.get("text").map_or_default(join_text);
            match &mut stream {
                Some((current, buffer)) if *current == name => buffer.push_str(&text),
                _ => {
                    if let Some((name, text)) = stream.take() {
                        stream_output(out, name, &text);
                    }
                    stream = Some((name, text));
                }
            }
            continue;
        }
        if let Some((name, text)) = stream.take() {
            stream_output(out, name, &text);
        }
        match kind {
            Some("error") => error_output(out, output),
            Some("display_data" | "execute_result") => rich_output(out, output, context),
            _ => {}
        }
    }
    if let Some((name, text)) = stream {
        stream_output(out, name, &text);
    }
}

fn stream_output(out: &mut Rendered, name: &str, text: &str) {
    let class = if name == "stderr" {
        "nb-output nb-stderr"
    } else {
        "nb-output"
    };
    preformatted(out, class, text);
}

fn error_output(out: &mut Rendered, output: &Value) {
    let traceback: Vec<&str> = output
        .get("traceback")
        .and_then(Value::as_array)
        .map_or_default(|lines| lines.iter().filter_map(Value::as_str).collect());
    let text = if traceback.is_empty() {
        let field = |key| output.get(key).and_then(Value::as_str).unwrap_or_default();
        format!("{}: {}", field("ename"), field("evalue"))
    } else {
        traceback.join("\n")
    };
    preformatted(out, "nb-output nb-error", &text);
}

/// Writes terminal text as a `<pre>` in an output element, unless it is
/// empty once its control sequences are gone.
fn preformatted(out: &mut Rendered, class: &str, text: &str) {
    let text = terminal_text(text);
    if text.is_empty() {
        return;
    }
    out.html.push_str("<div class=\"");
    out.html.push_str(class);
    out.html.push_str("\"><pre>");
    out.html.push_str(&escape(&text));
    out.html.push_str("</pre></div>");
}

fn rich_output(out: &mut Rendered, output: &Value, context: &Context<'_>) {
    let Some(data) = output.get("data").and_then(Value::as_object) else {
        return;
    };
    let metadata = output.get("metadata").and_then(Value::as_object);
    for mime in PREFERRED {
        let html = match *mime {
            "text/html" | "image/svg+xml" => data.get(*mime).map(|v| sanitize(&join_text(v))),
            "image/png" | "image/jpeg" => image_file(data, mime).map(|(name, bytes, _)| {
                let html = image_tag(&name, metadata.and_then(|m| m.get(*mime)), context);
                out.add_file(name, bytes);
                html
            }),
            "text/markdown" => data.get(*mime).map(|v| {
                let source = join_text(v);
                sanitize(&markdown::to_html(&source, context.links))
            }),
            _ => data.get(*mime).map(|v| {
                let text = terminal_text(&join_text(v));
                format!("<pre>{}</pre>", escape(&text))
            }),
        };
        if let Some(html) = html {
            // Markup that sanitises to nothing publishes nothing.
            if html.trim().is_empty() {
                return;
            }
            out.html.push_str("<div class=\"nb-output\">");
            out.html.push_str(&html);
            out.html.push_str("</div>");
            return;
        }
    }
}

/// An `<img>` for an image file, with the alt text, width and height the
/// output's metadata gives for its type (`{"image/png": {"alt": …}}`, as
/// `IPython.display.Image(alt=…)` writes it).
fn image_tag(name: &str, metadata: Option<&Value>, context: &Context<'_>) -> String {
    let text = |key: &str| metadata.and_then(|m| m.get(key));
    let alt = text("alt").and_then(Value::as_str).unwrap_or_default();
    let mut tag = format!(
        "<img src=\"{}\" alt=\"{}\"",
        escape(&(context.images)(name)),
        escape(alt)
    );
    for key in ["width", "height"] {
        if let Some(size) = text(key).and_then(Value::as_u64) {
            let _ = write!(tag, " {key}=\"{size}\"");
        }
    }
    tag.push('>');
    tag
}

/// The file of a base64 image in a MIME bundle, as (name, bytes, MIME
/// type), if it is there and decodes.
fn image_file(data: &Map<String, Value>, mime: &str) -> Option<(String, Vec<u8>, &'static str)> {
    let (mime, extension) = IMAGE_FILES.iter().find(|(m, _)| *m == mime)?;
    let encoded: String = join_text(data.get(*mime)?)
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .ok()?;
    let hash = blake3::hash(&bytes).to_hex();
    Some((format!("nb-{}.{extension}", &hash[..16]), bytes, mime))
}

/// The file of the cell attachment `name`, as (file name, bytes): its
/// first image type that is published as a file.
fn attachment_file(attachments: &Map<String, Value>, name: &str) -> Option<(String, Vec<u8>)> {
    let bundle = attachments.get(name)?.as_object()?;
    IMAGE_FILES
        .iter()
        .find_map(|(mime, _)| image_file(bundle, mime))
        .map(|(file, bytes, _)| (file, bytes))
}

/// A string, or a list of strings joined, as nbformat stores text.
fn join_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(lines) => lines.iter().filter_map(Value::as_str).collect(),
        _ => String::new(),
    }
}

/// Terminal output as plain text: escape sequences (colours, cursor
/// movement, titles) and other control characters removed, and a line
/// rewritten after a carriage return keeping only what was written last.
fn terminal_text(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.next() {
                // CSI: parameters and intermediates, then a final byte.
                Some('[') => {
                    for c in chars.by_ref() {
                        if ('\u{40}'..='\u{7e}').contains(&c) {
                            break;
                        }
                    }
                }
                // OSC and other strings: up to BEL or ESC \.
                Some(']' | 'P' | 'X' | '^' | '_') => {
                    while let Some(c) = chars.next() {
                        if c == '\u{7}' {
                            break;
                        }
                        if c == '\u{1b}' {
                            if chars.peek() == Some(&'\\') {
                                chars.next();
                            }
                            break;
                        }
                    }
                }
                // Any other escape is two characters long.
                _ => {}
            },
            // The 8-bit CSI.
            '\u{9b}' => {
                for c in chars.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&c) {
                        break;
                    }
                }
            }
            '\n' | '\t' | '\r' => plain.push(c),
            c if c.is_control() => {}
            c => plain.push(c),
        }
    }
    if !plain.contains('\r') {
        return plain;
    }
    plain
        .split('\n')
        .map(|line| {
            let line = line.trim_end_matches('\r');
            line.rsplit('\r').next().unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The body of a notebook record as a page shows it: links resolved as in
/// the record's Markdown fields, images referred to at the record's URL,
/// and the image files added to the render's files at their output paths.
/// `absolute` makes the URLs absolute, for feeds.
pub(crate) fn page_html(
    ctx: &Ctx,
    record: &Record,
    notebook: &Notebook,
    absolute: Option<&dyn Fn(&str) -> String>,
) -> String {
    let page = record.url_path();
    let finish = |url: String| match absolute {
        Some(absolute) => absolute(&url),
        None => url,
    };
    let link = |target: &str| finish(links::resolve(ctx, target, page));
    let image = |name: &str| {
        finish(links::under_base(
            ctx,
            &links::encode(&format!("{page}{name}")),
        ))
    };
    let context = Context::new().with_links(&link).with_images(&image);
    let rendered = render(notebook, &context);
    let directory = page.trim_start_matches('/');
    for (name, bytes) in rendered.files {
        ctx.files.add(format!("{directory}{name}"), bytes);
    }
    rendered.html
}
