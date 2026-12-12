//! `marky --thumbnail <input> <output.png> <size>`: a freedesktop thumbnailer.
//!
//! Draws a plain page with Cairo and Pango: the first heading, then the opening text with Markdown
//! and HTML marks removed and later headings in bold. No display or WebKit is needed, so it is fast
//! and works where GNOME runs thumbnailers (a bubblewrap sandbox without a display). WebKit can't
//! snapshot a view that isn't on screen, and showing one would flash a window for every file.
use gtk::glib;
use marky_core::render::decode_text;
use regex::Regex;
use std::path::Path;
use std::sync::OnceLock;

/// Page size the thumbnail is drawn at before scaling (portrait, like a sheet).
const PAGE_W: i32 = 860;
const PAGE_H: i32 = 1100;

pub fn run(input: &Path, output: &Path, size: u32) -> glib::ExitCode {
    let Ok(bytes) = std::fs::read(input) else { return glib::ExitCode::FAILURE };
    if size == 0 || !text_thumbnail(&decode_text(&bytes), input, output, size) {
        return glib::ExitCode::FAILURE;
    }
    glib::ExitCode::SUCCESS
}

fn text_thumbnail(text: &str, input: &Path, output: &Path, size: u32) -> bool {
    let scale = size as f64 / PAGE_H as f64;
    let (tw, th) = (((PAGE_W as f64 * scale).round() as i32).max(1), size as i32);
    let Ok(surface) = cairo::ImageSurface::create(cairo::Format::Rgb24, tw, th) else { return false };
    {
        let Ok(cr) = cairo::Context::new(&surface) else { return false };
        cr.scale(scale, scale);
        cr.set_source_rgb(1.0, 1.0, 1.0);
        let _ = cr.paint();

        let (title, lines) = plain_text(text, input);
        let body: Vec<String> = lines
            .iter()
            .map(|(heading, l)| {
                let l = glib::markup_escape_text(l);
                if *heading { format!("<b>{l}</b>") } else { l.to_string() }
            })
            .collect();
        let layout = pangocairo::functions::create_layout(&cr);
        layout.set_width((PAGE_W - 120) * pango::SCALE);
        layout.set_wrap(pango::WrapMode::WordChar);
        layout.set_markup(&format!(
            "<span font_desc=\"Sans Bold 40\">{}</span>\n\n<span font_desc=\"Sans 20\">{}</span>",
            glib::markup_escape_text(&title),
            body.join("\n")
        ));
        cr.set_source_rgb(0.12, 0.14, 0.16);
        cr.move_to(60.0, 60.0);
        pangocairo::functions::show_layout(&cr, &layout);
    }
    write_png(&surface, output)
}

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).unwrap())
}

/// Inline Markdown and HTML reduced to their text.
fn strip_inline(s: &str) -> String {
    static IMAGE: OnceLock<Regex> = OnceLock::new();
    static LINK: OnceLock<Regex> = OnceLock::new();
    static TAG: OnceLock<Regex> = OnceLock::new();
    let s = re(&IMAGE, r"!\[[^\]]*\]\([^)]*\)").replace_all(s, "");
    let s = re(&LINK, r"\[([^\]]*)\]\([^)]*\)").replace_all(&s, "$1");
    let s = re(&TAG, r"</?[A-Za-z][^>]*>").replace_all(&s, "");
    let s = s.replace(['*', '`'], "").replace("__", "");
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The first `#` heading (else the file name), and up to 40 lines of text: `(is_heading, text)`.
fn plain_text(text: &str, input: &Path) -> (String, Vec<(bool, String)>) {
    let mut lines = text.lines().peekable();
    if lines.peek().map(|l| l.trim_end() == "---").unwrap_or(false) {
        lines.next();
        for l in lines.by_ref() {
            if l.trim_end() == "---" || l.trim_end() == "..." {
                break;
            }
        }
    }
    let mut title = None;
    let mut out: Vec<(bool, String)> = Vec::new();
    let mut in_code = false;
    for line in lines {
        let t = line.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            in_code = !in_code;
            continue;
        }
        if t.starts_with("<!--") || t.starts_with("[!") || t.trim_start_matches(['>', ' ']).starts_with("[!") {
            continue;
        }
        let heading = !in_code && t.starts_with('#');
        let content = if in_code { t.to_string() } else { strip_inline(t.trim_start_matches(['#', '>', '-', '*', '+', ' '])) };
        if heading && title.is_none() && out.is_empty() && t.starts_with("# ") {
            title = Some(content);
            continue;
        }
        if content.is_empty() {
            if out.last().map(|(_, l)| !l.is_empty()).unwrap_or(false) {
                out.push((false, String::new()));
            }
            continue;
        }
        out.push((heading, content));
        if out.len() >= 40 {
            break;
        }
    }
    let name = input.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    (title.unwrap_or(name), out)
}

/// Writes to a temporary name first, so a failed write never leaves a partial thumbnail.
fn write_png(surface: &cairo::ImageSurface, output: &Path) -> bool {
    let tmp = output.with_extension("png.part");
    let ok = std::fs::File::create(&tmp).ok().map(|mut f| surface.write_to_png(&mut f).is_ok()).unwrap_or(false);
    if ok && std::fs::rename(&tmp, output).is_ok() {
        return true;
    }
    let _ = std::fs::remove_file(&tmp);
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_strips_markup() {
        let md = "---\ntitle: x\n---\n# T\n\nPress <kbd>F</kbd> and [link](x.md) ![img](a.png) **bold**\n\n> [!TIP]\n> Tip text\n\n## Sub\n";
        let (title, lines) = plain_text(md, Path::new("/d/f.md"));
        assert_eq!(title, "T");
        let joined: Vec<&str> = lines.iter().map(|(_, l)| l.as_str()).collect();
        assert!(joined.contains(&"Press F and link bold"), "{joined:?}");
        assert!(joined.contains(&"Tip text"), "{joined:?}");
        assert!(!joined.iter().any(|l| l.contains("[!TIP]") || l.contains('<') || l.contains("](")), "{joined:?}");
        assert!(lines.contains(&(true, "Sub".to_string())), "{lines:?}");
    }
}
