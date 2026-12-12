//! Renders Markdown with the shared JavaScript renderer (`Shared/Resources/render.js`), in a
//! JavaScriptCore context of its own, exactly as the Mac app does.
use crate::resources;
use serde::Deserialize;
use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Heading {
    pub level: u8,
    pub text: String,
    pub id: String,
}

#[derive(Debug, Clone, Default)]
pub struct Output {
    pub html: String,
    pub headings: Vec<Heading>,
    pub title: Option<String>,
    /// ```mermaid sources with no drawing yet; shown as code until `store_mermaid` has them.
    pub mermaid_pending: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawOutput {
    html: String,
    #[serde(default)]
    headings: Vec<Heading>,
    title: Option<String>,
    mermaid_pending: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderOptions {
    pub highlight: bool,
    pub typographer: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        RenderOptions { highlight: true, typographer: true }
    }
}

/// A drawn Mermaid diagram, or why it couldn't be drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum MermaidResult {
    Svg { svg: String, width: u32, height: u32 },
    Error(String),
}

#[derive(Debug)]
pub struct RenderError(pub String);

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "renderer: {}", self.0)
    }
}

impl std::error::Error for RenderError {}

pub struct Renderer {
    context: jsc::Context,
    wavedrom_loaded: bool,
}

impl Renderer {
    /// The renderer with the scripts the Mac app loads, in the same order.
    pub fn new() -> Result<Renderer, RenderError> {
        Self::from_scripts(&["markdown-it.min", "markdown-it-footnote.min", "markdown-it-emoji.min", "highlight.min", "render"])
    }

    /// A renderer with only the named scripts (`resources::script` names) evaluated.
    pub fn from_scripts(names: &[&str]) -> Result<Renderer, RenderError> {
        let context = jsc::Context::new();
        for name in names {
            let source = resources::script(name).ok_or_else(|| RenderError(format!("no script {name}")))?;
            context.evaluate_with_source_uri(source, &format!("marky:///{name}.js"), 1);
            if let Some(e) = context.exception() {
                return Err(RenderError(format!("{name}.js: {}", e.message().unwrap_or_default())));
            }
        }
        Ok(Renderer { context, wavedrom_loaded: false })
    }

    pub fn wavedrom_loaded(&self) -> bool {
        self.wavedrom_loaded
    }

    /// WaveDrom (~130 KB) is evaluated only once a document mentions it, as on Mac.
    fn load_wavedrom_if_needed(&mut self, markdown: &str) {
        if self.wavedrom_loaded || !markdown.to_ascii_lowercase().contains("wavedrom") {
            return;
        }
        self.wavedrom_loaded = true;
        if let Some(source) = resources::script("wavedrom.min") {
            self.context.evaluate_with_source_uri(source, "marky:///wavedrom.min.js", 1);
            self.context.clear_exception();
        }
    }

    pub fn render(&mut self, markdown: &str, opts: &RenderOptions) -> Output {
        self.load_wavedrom_if_needed(markdown);
        self.try_render(markdown, opts).unwrap_or_else(|| {
            self.context.clear_exception();
            Output { html: format!("<pre>{}</pre>", markdown.replace('&', "&amp;").replace('<', "&lt;")), ..Output::default() }
        })
    }

    fn try_render(&self, markdown: &str, opts: &RenderOptions) -> Option<Output> {
        let function = self.context.value("markyRender").filter(|f| f.is_function())?;
        let opts_json = format!("{{\"highlight\":{},\"typographer\":{}}}", opts.highlight, opts.typographer);
        let args = [jsc::Value::new_string(&self.context, Some(markdown)), jsc::Value::from_json(&self.context, &opts_json)];
        let result = function.function_callv(&args)?;
        if self.context.exception().is_some() || !result.is_string() {
            return None;
        }
        let raw: RawOutput = serde_json::from_str(&result.to_str()).ok()?;
        Some(Output { html: raw.html, headings: raw.headings, title: raw.title, mermaid_pending: raw.mermaid_pending.unwrap_or_default() })
    }

    /// Hands drawn diagrams to the renderer; the next render shows them.
    pub fn store_mermaid(&mut self, results: &HashMap<String, MermaidResult>) {
        let map: serde_json::Map<String, serde_json::Value> = results
            .iter()
            .map(|(src, r)| {
                let v = match r {
                    MermaidResult::Svg { svg, width, height } => {
                        serde_json::json!({ "svg": svg, "width": width.to_string(), "height": height.to_string() })
                    }
                    MermaidResult::Error(e) => serde_json::json!({ "error": e }),
                };
                (src.clone(), v)
            })
            .collect();
        let Some(store) = self.context.value("markyMermaidStore").filter(|f| f.is_function()) else { return };
        let arg = jsc::Value::from_json(&self.context, &serde_json::Value::Object(map).to_string());
        let _ = store.function_callv(&[arg]);
        self.context.clear_exception();
    }
}

/// UTF-8, else UTF-16 with a byte-order mark, else UTF-8 with replacement characters.
pub fn decode_text(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.strip_prefix('\u{feff}').unwrap_or(s).to_string();
    }
    let utf16 = |le: bool| {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) })
            .collect();
        String::from_utf16(&units).ok()
    };
    match bytes {
        [0xFF, 0xFE, ..] => utf16(true),
        [0xFE, 0xFF, ..] => utf16(false),
        _ => None,
    }
    .unwrap_or_else(|| String::from_utf8_lossy(bytes).into_owned())
}
