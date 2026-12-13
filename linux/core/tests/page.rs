use marky_core::page::{error_page, page, Theme};
use marky_core::settings::{Settings, Style};

#[test]
fn page_has_csp_and_theme() {
    let html = page("<p>x</p>", "T", &Settings::default(), Theme::Dark);
    assert!(html.contains("script-src 'none'"));
    // A <base href> in a document must not redirect relative links and images to another host.
    assert!(html.contains("base-uri 'none'") && html.contains("form-action 'none'"));
    assert!(html.contains("data-theme=\"dark\""));
    assert!(html.contains("class=\"markdown-body\""));
    assert!(html.contains("<title>T</title>"));
    assert!(html.contains("<p>x</p>"));
    let html = page("", "<b>", &Settings::default(), Theme::Light);
    assert!(html.contains("<title>&lt;b&gt;</title>"));
    assert!(html.contains("data-theme=\"light\""));
}

#[test]
fn marky_style_has_no_github_class() {
    let settings = Settings { style: Style::Marky, ..Settings::default() };
    let html = page("<p>x</p>", "T", &settings, Theme::Light);
    assert!(html.contains("<article id=\"content\">"));
    assert!(html.contains("<html data-theme=\"light\">"));
}

#[test]
fn script_in_markdown_stays_inert() {
    // Raw HTML passes through the renderer; the page's policy is what stops it.
    let mut r = marky_core::render::Renderer::new().unwrap();
    let out = r.render("<script>document.title='pwned'</script>", &Default::default());
    let html = page(&out.html, "T", &Settings::default(), Theme::Light);
    assert!(html.contains("default-src 'none'") && html.contains("script-src 'none'"));
}

#[test]
fn error_page_escapes_message() {
    let html = error_page("Can't open <x>", Theme::Light);
    assert!(html.contains("Can't open &lt;x&gt;"));
    assert!(html.contains("script-src 'none'"));
}
