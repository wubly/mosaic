use super::*;

fn parse(s: &str) -> Args {
    Args::parse(s.split_whitespace().map(String::from))
}

#[test]
fn parses_flags() {
    let a = parse("--data-dir /tmp/x --reset-window a.mp3");
    assert_eq!(a.data_dir, Some(PathBuf::from("/tmp/x")));
    assert!(a.reset_window);
    assert_eq!(a.files, [PathBuf::from("a.mp3")]);
    assert!(parse("--version").version);
}

#[test]
fn parses_youtube_signin() {
    assert!(parse("--youtube-signin").youtube_signin);
    assert!(!parse("--version").youtube_signin);
}

#[test]
fn debug_cmd_takes_the_rest() {
    let a = parse("--debug-cmd sc-search --version");
    assert_eq!(a.debug_cmd.unwrap(), ["sc-search", "--version"]);
    assert!(!a.version);
}
