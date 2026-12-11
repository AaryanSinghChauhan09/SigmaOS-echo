use pretty_assertions::assert_eq;
use sigmaos_echo::{parse_opts, render, unescape};
use std::io::Cursor;

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn plain_args() {
    let mut c = Cursor::new(Vec::new());
    render(&s(&["hello", "world"]), &mut c).unwrap();
    assert_eq!(String::from_utf8(c.into_inner()).unwrap(), "hello world\n");
}

#[test]
fn no_newline_flag() {
    let mut c = Cursor::new(Vec::new());
    render(&s(&["-n", "hi"]), &mut c).unwrap();
    assert_eq!(String::from_utf8(c.into_inner()).unwrap(), "hi");
}

#[test]
fn escapes_enabled() {
    let mut c = Cursor::new(Vec::new());
    render(&s(&["-e", "a\\tb"]), &mut c).unwrap();
    assert_eq!(String::from_utf8(c.into_inner()).unwrap(), "a\tb\n");
}

#[test]
fn backslash_c_truncates() {
    let mut c = Cursor::new(Vec::new());
    render(&s(&["-e", "ab\\ccd", "ef"]), &mut c).unwrap();
    assert_eq!(String::from_utf8(c.into_inner()).unwrap(), "ab");
}

#[test]
fn octal_and_hex() {
    assert_eq!(unescape("\\0101"), vec![b'A']);
    assert_eq!(unescape("\\x41"), vec![b'A']);
}

#[test]
fn opts_parsing() {
    let args = s(&["-n", "-e", "x"]);
    let (o, rest) = parse_opts(&args);
    assert!(!o.newline);
    assert!(o.escapes);
    assert_eq!(rest, s(&["x"]));
}
