//! Command-line arguments (`args[0]` is the program name).
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Open these files in viewer windows (none: ask for one).
    Open(Vec<PathBuf>),
    /// A quick view of one file.
    Quick(PathBuf),
    /// Write a thumbnail PNG (freedesktop thumbnailer).
    Thumbnail { input: PathBuf, output: PathBuf, size: u32 },
    /// Add "Quick view" to Files (Nautilus) for this user.
    InstallIntegration,
    Help,
    Version,
}

pub const USAGE: &str = "Usage:
  marky [FILE…]                         Open Markdown files
  marky --quick FILE                    Quick view of a file (Esc or Space closes it)
  marky --thumbnail IN OUT SIZE         Write a thumbnail PNG (used by file managers)
  marky --install-file-manager-integration
                                        Add \"Quick view\" to Files (Nautilus)
  marky --help | --version";

pub fn parse(args: &[String]) -> Result<Command, String> {
    let rest: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    match rest.as_slice() {
        ["--help" | "-h", ..] => Ok(Command::Help),
        ["--version"] => Ok(Command::Version),
        ["--install-file-manager-integration"] => Ok(Command::InstallIntegration),
        ["--quick", file] => Ok(Command::Quick(PathBuf::from(file))),
        ["--quick", ..] => Err("--quick takes one file".into()),
        ["--thumbnail", input, output, size] => {
            let size = size.parse().map_err(|_| format!("not a size: {size}"))?;
            Ok(Command::Thumbnail { input: input.into(), output: output.into(), size })
        }
        ["--thumbnail", ..] => Err("--thumbnail takes an input, an output and a size".into()),
        _ => {
            let mut files = Vec::new();
            let mut options_done = false;
            for a in rest {
                if !options_done && a == "--" {
                    options_done = true;
                } else if !options_done && a.starts_with('-') && a.len() > 1 {
                    return Err(format!("unknown option {a}"));
                } else {
                    files.push(PathBuf::from(a));
                }
            }
            Ok(Command::Open(files))
        }
    }
}
