//! One renderer per process, made on first use and kept warm for later windows.
use marky_core::render::{Output, Renderer};
use marky_core::settings::Settings;
use std::cell::RefCell;

thread_local! {
    static RENDERER: RefCell<Option<Renderer>> = const { RefCell::new(None) };
}

pub fn with_renderer<T>(f: impl FnOnce(&mut Renderer) -> T) -> Option<T> {
    RENDERER.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Renderer::new().map_err(|e| eprintln!("marky: {e}")).ok();
        }
        slot.as_mut().map(f)
    })
}

pub fn render(text: &str, settings: &Settings) -> Output {
    with_renderer(|r| r.render(text, &settings.render_options())).unwrap_or_else(|| Output {
        html: format!("<pre>{}</pre>", text.replace('&', "&amp;").replace('<', "&lt;")),
        ..Output::default()
    })
}
