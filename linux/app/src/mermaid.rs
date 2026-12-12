//! Draws ```mermaid blocks. Mermaid lays out text, so it needs a real page: it runs in the viewer's
//! own WebView, in the app's script world (document scripts never run). It is loaded only for a
//! page that has diagrams still to draw; the SVGs are handed to the renderer, which then shows
//! them as images (as on Mac).
use crate::window::WORLD;
use gtk::{gio, glib};
use marky_core::render::MermaidResult;
use std::collections::HashMap;
use webkit::prelude::*;

/// From the Mac app (`MermaidRenderer.helper`): draws one diagram and turns it into a standalone
/// image with its natural size, removing what Mermaid leaves in the page.
const HELPER: &str = r#"
mermaid.initialize({ startOnLoad: false, securityLevel: "strict", theme: "default",
                     htmlLabels: false, flowchart: { htmlLabels: false } });
globalThis.markyMermaid = async function (source, id) {
  try {
    var svg = (await mermaid.render(id, source)).svg;
    var doc = new DOMParser().parseFromString(svg, "image/svg+xml");
    var root = doc.documentElement;
    var box = (root.getAttribute("viewBox") || "").trim().split(/[\s,]+/).map(Number);
    var width = box.length === 4 && box[2] > 0 ? box[2] : parseFloat(root.getAttribute("width")) || 600;
    var height = box.length === 4 && box[3] > 0 ? box[3] : parseFloat(root.getAttribute("height")) || 400;
    width = Math.ceil(width); height = Math.ceil(height);
    root.setAttribute("width", width);
    root.setAttribute("height", height);
    root.style.removeProperty("max-width");
    return { svg: new XMLSerializer().serializeToString(root), width: width, height: height };
  } catch (e) {
    return { error: String(e && e.message || e).trim() };
  } finally {
    ["d" + id, id].forEach(function (x) { var el = document.getElementById(x); if (el) el.remove(); });
  }
};
"#;

/// Loads Mermaid (when the page doesn't have it yet) and draws every source. An indirect `eval`
/// runs the bundle as a script in the world's global scope; a function body would make its
/// top-level declarations local. Everything goes through one async call because WebKitGTK's
/// `evaluate_javascript` and `call_async_javascript_function` don't share globals.
/// The bundle is strict code, and strict `eval` code keeps its top-level `var`s to itself, while
/// the bundle's last line reads its namespace back from `globalThis`: the namespace object is
/// made global first and the bundle's `var` is pointed at it (see `bundle`).
const BODY: &str = "if (typeof globalThis.markyMermaid !== 'function') {\n\
  globalThis.__esbuild_esm_mermaid_nm = globalThis.__esbuild_esm_mermaid_nm || {};\n\
  (0, eval)(mermaid + '\\n;' + helper);\n\
}\n\
var out = {}, i = 0;\n\
for (const s of JSON.parse(sources)) out[s] = await globalThis.markyMermaid(s, 'marky-mermaid-' + (i++));\n\
return JSON.stringify(out);";

/// Draws every source in the page loaded in `view` and calls `done` with the results.
pub fn draw(view: &webkit::WebView, sources: Vec<String>, done: impl FnOnce(HashMap<String, MermaidResult>) + 'static) {
    let Some(mermaid) = marky_core::resources::script("mermaid.min") else {
        return done(failed(&sources, "Mermaid is missing from this build."));
    };
    if std::env::var_os("MARKY_DEBUG").is_some() {
        eprintln!("marky: drawing {} Mermaid diagram(s)", sources.len());
    }
    let args = glib::VariantDict::new(None);
    // WebKit takes only basic values as arguments, so the list goes over as JSON.
    args.insert_value("sources", &serde_json::to_string(&sources).unwrap_or_default().to_variant());
    args.insert_value("mermaid", &bundle(mermaid).to_variant());
    args.insert_value("helper", &HELPER.to_variant());
    view.call_async_javascript_function(BODY, Some(&args.end()), Some(WORLD), None, gio::Cancellable::NONE, move |r| {
        if let Err(e) = &r {
            eprintln!("marky: Mermaid: {e}");
        }
        let parsed = r.ok().and_then(|v| serde_json::from_str::<HashMap<String, serde_json::Value>>(&v.to_str()).ok());
        let Some(map) = parsed else { return done(failed(&sources, "Mermaid could not be loaded.")) };
        done(sources.iter().map(|s| (s.clone(), to_result(map.get(s)))).collect());
    });
}

/// The bundle with its namespace `var` bound to the global one (see `BODY`); nothing else changes.
fn bundle(source: &str) -> String {
    source.replacen(
        "var __esbuild_esm_mermaid_nm;",
        "var __esbuild_esm_mermaid_nm = globalThis.__esbuild_esm_mermaid_nm;",
        1,
    )
}

fn to_result(v: Option<&serde_json::Value>) -> MermaidResult {
    let Some(v) = v else { return MermaidResult::Error("Mermaid returned nothing.".into()) };
    match (v.get("svg").and_then(|s| s.as_str()), v.get("width").and_then(|w| w.as_f64()), v.get("height").and_then(|h| h.as_f64())) {
        (Some(svg), Some(w), Some(h)) => MermaidResult::Svg { svg: svg.to_string(), width: w as u32, height: h as u32 },
        _ => MermaidResult::Error(v.get("error").and_then(|e| e.as_str()).unwrap_or("unknown error").to_string()),
    }
}

fn failed(sources: &[String], message: &str) -> HashMap<String, MermaidResult> {
    sources.iter().map(|s| (s.clone(), MermaidResult::Error(message.to_string()))).collect()
}
