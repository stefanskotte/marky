use adw::prelude::*;
use webkit::prelude::*;

fn main() -> gtk::glib::ExitCode {
    let app = adw::Application::builder().application_id("dk.enhance_it.Marky").build();
    app.connect_activate(|app| {
        let view = webkit::WebView::new();
        view.load_html("<h1>hello</h1>", None);
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Marky")
            .default_width(900)
            .default_height(700)
            .content(&view)
            .build();
        window.present();
    });
    app.run()
}
