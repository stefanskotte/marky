use adw::prelude::*;
use marky_core::page::{page, Theme};
use marky_core::render::{decode_text, Renderer};
use marky_core::settings::Settings;
use webkit::prelude::*;

mod thumbnail;

// Placeholder until the viewer window (stage 1, task 5): shows the file given on the command line.
fn main() -> gtk::glib::ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--thumbnail") {
        return match (args.get(2), args.get(3), args.get(4).and_then(|s| s.parse().ok())) {
            (Some(i), Some(o), Some(size)) => thumbnail::run(i.as_ref(), o.as_ref(), size),
            _ => gtk::glib::ExitCode::FAILURE,
        };
    }
    let path = args.get(1).map(std::path::PathBuf::from);
    let app = adw::Application::builder().application_id("dk.enhance_it.Marky").build();
    app.connect_activate(move |app| {
        let view = webkit::WebView::new();
        if let Some(s) = WebViewExt::settings(&view) {
            s.set_enable_javascript_markup(false);
        }
        let settings = Settings::load();
        let theme = if adw::StyleManager::default().is_dark() { Theme::Dark } else { Theme::Light };
        match &path {
            Some(p) => {
                let p = std::fs::canonicalize(p).unwrap_or(p.clone());
                let text = decode_text(&std::fs::read(&p).unwrap_or_default());
                let out = Renderer::new().unwrap().render(&text, &settings.render_options());
                let base = format!("file://{}/", p.parent().unwrap().display());
                view.load_html(&page(&out.html, out.title.as_deref().unwrap_or(""), &settings, theme), Some(&base));
            }
            None => view.load_html("<h1>hello</h1>", None),
        }
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Marky")
            .default_width(900)
            .default_height(860)
            .content(&view)
            .build();
        window.present();
    });
    app.run_with_args(&[""; 0])
}
