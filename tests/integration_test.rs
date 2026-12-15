use pretty_assertions::assert_eq;
use sigmaos_echo::{render, scan_options};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::Command;

fn b(args: &[&[u8]]) -> Vec<Vec<u8>> {
    args.iter().map(|a| a.to_vec()).collect()
}

fn render_str(args: &[&[u8]]) -> Vec<u8> {
    let scan = scan_options(&b(args));
    let operands = &b(args)[scan.first_operand..];
    let mut out = Vec::new();
    render(operands, scan.display_return, scan.do_v9, false, &mut out);
    out
}

#[test]
fn plain_args() {
    assert_eq!(render_str(&[b"hello", b"world"]), b"hello world\n");
}

#[test]
fn no_newline_flag() {
    assert_eq!(render_str(&[b"-n", b"hi"]), b"hi");
    assert_eq!(render_str(&[b"-n"]), b"");
}

#[test]
fn escapes_enabled() {
    assert_eq!(render_str(&[b"-e", b"a\\tb"]), b"a\tb\n");
    assert_eq!(render_str(&[b"-e", b"-E", b"a\\tb"]), b"a\\tb\n");
}

#[test]
fn backslash_c_truncates_everything() {
    assert_eq!(render_str(&[b"-e", b"ab\\ccd", b"ef"]), b"ab");
    assert_eq!(render_str(&[b"-e", b"a", b"b\\c", b"c"]), b"a b");
}

#[test]
fn octal_and_hex_escapes() {
    assert_eq!(render_str(&[b"-e", b"\\0101\\x42"]), b"AB\n");
    assert_eq!(render_str(&[b"-e", b"\\0"]), b"\0\n");
    assert_eq!(render_str(&[b"-e", b"\\08"]), b"\x008\n");
    assert_eq!(render_str(&[b"-e", b"\\x4"]), b"\x04\n");
    assert_eq!(render_str(&[b"-e", b"\\x"]), b"\\x\n");
    assert_eq!(render_str(&[b"-e", b"\\8"]), b"\\8\n");
    assert_eq!(render_str(&[b"-e", b"trail\\"]), b"trail\\\n");
}

#[test]
fn option_scan_edge_cases() {
    // invalid option char → literal echo of everything from that arg
    assert_eq!(render_str(&[b"-n", b"-nx", b"foo"]), b"-nx foo");
    // "-" alone is an operand
    assert_eq!(render_str(&[b"-n", b"-", b"x"]), b"- x");
    // "--" contains '-' → literal
    assert_eq!(render_str(&[b"--", b"x"]), b"-- x\n");
    // options only scanned at the front
    assert_eq!(render_str(&[b"foo", b"-n"]), b"foo -n\n");
    // mixed valid flags
    assert_eq!(render_str(&[b"-neE", b"a\\tb"]), b"a\\tb");
    assert_eq!(render_str(&[b"-eE", b"a\\tb"]), b"a\\tb\n");
}

#[test]
fn posixly_correct_forces_escapes() {
    let args = b(&[b"a\\nb"]);
    let mut out = Vec::new();
    render(&args, true, false, true, &mut out);
    assert_eq!(out, b"a\nb\n");
}

// ---------------------------------------------------------------------------
// Binary differential vs /usr/bin/echo (GNU 9.4), argv[0]-normalized.
// ---------------------------------------------------------------------------

fn run(bin: &PathBuf, args: &[Vec<u8>], posix: bool) -> (Vec<u8>, Vec<u8>, i32) {
    let mut cmd = Command::new(bin);
    cmd.args(args.iter().map(|a| OsStr::from_bytes(a)));
    if posix {
        cmd.env("POSIXLY_CORRECT", "1");
    } else {
        cmd.env_remove("POSIXLY_CORRECT");
    }
    let out = cmd.output().unwrap();
    (out.stdout, out.stderr, out.status.code().unwrap_or(-1))
}

#[test]
fn differential_matrix() {
    let gnu = PathBuf::from("/usr/bin/echo");
    let our = PathBuf::from(env!("CARGO_BIN_EXE_echo"));
    let cases: Vec<Vec<&[u8]>> = vec![
        vec![b"hello"],
        vec![b"hello", b"world"],
        vec![b"-n", b"hi"],
        vec![b"-e", b"a\\tb\\nc"],
        vec![b"-E", b"a\\tb"],
        vec![b"-e", b"\\\\"],
        vec![b"-e", b"\\a\\b\\e\\f\\r\\v"],
        vec![b"-e", b"\\c", b"ignored"],
        vec![b"a\\cb", b"-e"],
        vec![b"--help"],
        vec![b"--version"],
        vec![b"--help", b"x"],
        vec![b"x", b"--help"],
        vec![b"--he"],
        vec![b"--v"],
        vec![b"-n", b"-nx", b"foo"],
        vec![b"-"],
        vec![b"--"],
        vec![b"-ne", b"a\\tb"],
        vec![b"-en", b"a\\tb"],
        vec![b"-Ee", b"a\\tb"],
        vec![b"foo", b"-n"],
        vec![b"-n", b"foo", b"-e", b"bar"],
        vec![],
        vec![b"-e"],
        vec![b"-n"],
        vec![b"-e", b"\\0"],
        vec![b"-e", b"\\0123"],
        vec![b"-e", b"\\777"],
        vec![b"-e", b"\\400"],
        vec![b"-e", b"\\x41\\x4"],
        vec![b"-e", b"\\xg"],
        vec![b"-e", b"\\q\\?"],
        vec![b"-e", b"tab\\tend"],
        vec![b"-e", b"\\\\n"],
        vec![b"-e", b"a\\"],
        vec![b"-e", b"\\"],
    ];
    let mut fails = 0;
    for posix in [false, true] {
        for c in &cases {
            let args: Vec<Vec<u8>> = c.iter().map(|a| a.to_vec()).collect();
            let (gs, ge, gr) = run(&gnu, &args, posix);
            let (os_, oe, or) = run(&our, &args, posix);
            // argv[0] differs ("/usr/bin/echo" vs cargo path) only inside
            // --help output; normalize by replacing prog paths.
            let gn = String::from_utf8_lossy(&gs)
                .replace("/usr/bin/echo", "PROG")
                .into_bytes();
            let on = String::from_utf8_lossy(&os_)
                .replace(our.to_str().unwrap(), "PROG")
                .into_bytes();
            if gn != on || ge != oe || gr != or {
                fails += 1;
                eprintln!(
                    "DIFF posix={} {:?}\n g:rc={} out={:?} err={:?}\n o:rc={} out={:?} err={:?}",
                    posix,
                    c,
                    gr,
                    &gn[..gn.len().min(100)],
                    &ge[..ge.len().min(100)],
                    or,
                    &on[..on.len().min(100)],
                    &oe[..oe.len().min(100)]
                );
            }
        }
    }
    assert_eq!(fails, 0);
}
