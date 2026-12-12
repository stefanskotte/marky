use marky_core::render::{decode_text, MermaidResult, RenderOptions, Renderer};
use std::collections::HashMap;

fn render(src: &str) -> marky_core::render::Output {
    Renderer::new().expect("renderer").render(src, &RenderOptions::default())
}

#[test]
fn renders_heading_and_outline() {
    let out = render("# Hi\n\n## Sub");
    assert_eq!(out.title.as_deref(), Some("Hi"));
    let ids: Vec<_> = out.headings.iter().map(|h| h.id.as_str()).collect();
    assert_eq!(ids, ["hi", "sub"]);
    assert_eq!(out.headings[1].level, 2);
    assert!(out.html.contains("<h1 id=\"hi\">"), "{}", out.html);
}

#[test]
fn highlights_code() {
    let out = render("```rust\nfn main(){}\n```");
    assert!(out.html.contains("hljs"), "{}", out.html);
}

#[test]
fn task_list_footnote_emoji() {
    let out = render("- [x] done\n\na[^1]\n\n[^1]: n\n\n:tada:");
    assert!(out.html.contains("type=\"checkbox\""), "{}", out.html);
    assert!(out.html.contains("footnote"), "{}", out.html);
    assert!(out.html.contains('🎉'), "{}", out.html);
}

#[test]
fn wavedrom_loads_only_when_needed() {
    let mut r = Renderer::new().unwrap();
    r.render("# plain", &RenderOptions::default());
    assert!(!r.wavedrom_loaded());
    let out = r.render("```wavedrom\n{ signal: [{ name: \"clk\", wave: \"p...\" }] }\n```", &RenderOptions::default());
    assert!(r.wavedrom_loaded());
    assert!(out.html.contains("class=\"wavedrom\""), "{}", out.html);
    assert!(out.html.contains("data:image/svg+xml"), "{}", out.html);
}

#[test]
fn mermaid_pending_then_stored() {
    let mut r = Renderer::new().unwrap();
    let src = "```mermaid\nflowchart LR\nA-->B\n```";
    let out = r.render(src, &RenderOptions::default());
    assert_eq!(out.mermaid_pending, vec!["flowchart LR\nA-->B\n".to_string()]);
    let mut results = HashMap::new();
    results.insert(
        "flowchart LR\nA-->B\n".to_string(),
        MermaidResult::Svg { svg: "<svg xmlns=\"http://www.w3.org/2000/svg\"/>".into(), width: 100, height: 50 },
    );
    r.store_mermaid(&results);
    let out = r.render(src, &RenderOptions::default());
    assert!(out.mermaid_pending.is_empty());
    assert!(out.html.contains("class=\"mermaid\""), "{}", out.html);
}

#[test]
fn decode_text_utf16_and_latin1() {
    let mut utf16 = vec![0xFF, 0xFE];
    for u in "# Å".encode_utf16() {
        utf16.extend_from_slice(&u.to_le_bytes());
    }
    assert_eq!(decode_text(&utf16), "# Å");
    assert!(decode_text(&[0x23, 0x20, 0xC5]).starts_with("# "));
    assert_eq!(decode_text("# ok".as_bytes()), "# ok");
}

#[test]
fn timing_readme() {
    let t = std::time::Instant::now();
    let mut r = Renderer::new().unwrap();
    let setup = t.elapsed();
    let readme = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../README.md")).unwrap();
    let t = std::time::Instant::now();
    let out = r.render(&readme, &RenderOptions::default());
    eprintln!("TIMING renderer setup {:?}, README render {:?}", setup, t.elapsed());
    assert!(out.html.len() > 1000);
}

#[test]
fn bad_render_falls_back_to_pre() {
    // Without markdown-it, markyRender throws; the source is shown escaped, as on Mac.
    let mut r = Renderer::from_scripts(&["render"]).unwrap();
    let out = r.render("a <b> & c", &RenderOptions::default());
    assert_eq!(out.html, "<pre>a &lt;b> &amp; c</pre>");
}
