use marky_core::settings::{Settings, Style};
use std::fs;

fn dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("marky-settings-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(d.join("marky")).unwrap();
    d
}

#[test]
fn settings_defaults_and_bad_file() {
    let d = dir("missing");
    let s = Settings::load_from(&d.join("marky/settings.toml"));
    assert_eq!(s, Settings::default());
    assert_eq!(s.style, Style::Github);
    assert!(s.highlight && s.typographer);

    let d = dir("set");
    fs::write(d.join("marky/settings.toml"), "style = \"marky\"\nhighlight = false\n").unwrap();
    let s = Settings::load_from(&d.join("marky/settings.toml"));
    assert_eq!(s.style, Style::Marky);
    assert!(!s.highlight);
    assert!(s.typographer);
    assert!(!s.render_options().highlight);

    let d = dir("bad");
    fs::write(d.join("marky/settings.toml"), "style = [[[").unwrap();
    assert_eq!(Settings::load_from(&d.join("marky/settings.toml")), Settings::default());
}

#[test]
fn remembering_the_integration_question_keeps_other_settings() {
    let d = dir("asked");
    let f = d.join("marky/settings.toml");
    fs::write(&f, "# mine\nstyle = \"marky\"\n").unwrap();
    Settings::remember_asked_integration(&f).unwrap();
    Settings::remember_asked_integration(&f).unwrap();
    let text = fs::read_to_string(&f).unwrap();
    assert!(text.contains("# mine"));
    assert_eq!(text.matches("asked_integration").count(), 1, "{text}");
    let s = Settings::load_from(&f);
    assert!(s.asked_integration);
    assert_eq!(s.style, Style::Marky);

    let d = dir("asked-new");
    let f = d.join("sub/marky/settings.toml");
    Settings::remember_asked_integration(&f).unwrap();
    assert!(Settings::load_from(&f).asked_integration);
}

#[test]
fn settings_path_follows_xdg_config_home() {
    std::env::set_var("XDG_CONFIG_HOME", "/tmp/xdg-test");
    assert_eq!(Settings::path(), std::path::PathBuf::from("/tmp/xdg-test/marky/settings.toml"));
}
