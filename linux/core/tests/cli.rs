use marky_core::cli::{parse, Command};
use std::path::PathBuf;

fn args(a: &[&str]) -> Vec<String> {
    std::iter::once("marky").chain(a.iter().copied()).map(String::from).collect()
}

#[test]
fn parse_commands() {
    assert_eq!(parse(&args(&[])), Ok(Command::Open(vec![])));
    assert_eq!(parse(&args(&["a.md", "b.md"])), Ok(Command::Open(vec![PathBuf::from("a.md"), PathBuf::from("b.md")])));
    assert_eq!(parse(&args(&["--quick", "a.md"])), Ok(Command::Quick(PathBuf::from("a.md"))));
    assert_eq!(
        parse(&args(&["--thumbnail", "i.md", "o.png", "256"])),
        Ok(Command::Thumbnail { input: PathBuf::from("i.md"), output: PathBuf::from("o.png"), size: 256 })
    );
    assert_eq!(parse(&args(&["--install-file-manager-integration"])), Ok(Command::InstallIntegration));
    assert_eq!(parse(&args(&["--help"])), Ok(Command::Help));
    assert_eq!(parse(&args(&["-h"])), Ok(Command::Help));
    assert_eq!(parse(&args(&["--version"])), Ok(Command::Version));
    // A file whose name starts with a dash, after "--".
    assert_eq!(parse(&args(&["--", "-odd.md"])), Ok(Command::Open(vec![PathBuf::from("-odd.md")])));
}

#[test]
fn parse_errors() {
    assert!(parse(&args(&["--bogus"])).is_err());
    assert!(parse(&args(&["--quick"])).is_err());
    assert!(parse(&args(&["--quick", "a.md", "b.md"])).is_err());
    assert!(parse(&args(&["--thumbnail", "i.md", "o.png"])).is_err());
    assert!(parse(&args(&["--thumbnail", "i.md", "o.png", "big"])).is_err());
}
