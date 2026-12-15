//! echo — display arguments, optionally interpreting backslash escapes.
//! Faithful port of GNU coreutils echo.c (byte-oriented).
#![forbid(unsafe_code)]

/// Result of scanning leading option operands.
pub struct Scan {
    /// index of first non-option operand
    pub first_operand: usize,
    /// -n seen
    pub display_return: bool,
    /// -e/-E state (do_v9 in C)
    pub do_v9: bool,
}

/// The C option scan: while arg starts with '-' and every following char
/// is e/E/n, consume it.  "-" or any invalid char stops scanning
/// (goto just_echo) leaving the arg as a literal operand.
pub fn scan_options(args: &[Vec<u8>]) -> Scan {
    let mut display_return = true;
    let mut do_v9 = false;
    let mut i = 0;
    while i < args.len() && args[i].first() == Some(&b'-') {
        let temp = &args[i][1..];
        if temp.is_empty() || !temp.iter().all(|c| matches!(c, b'e' | b'E' | b'n')) {
            break;
        }
        for &c in temp {
            match c {
                b'e' => do_v9 = true,
                b'E' => do_v9 = false,
                b'n' => display_return = false,
                _ => unreachable!(),
            }
        }
        i += 1;
    }
    Scan {
        first_operand: i,
        display_return,
        do_v9,
    }
}

fn hextobin(c: u8) -> u8 {
    match c {
        b'a'..=b'f' => c - b'a' + 10,
        b'A'..=b'F' => c - b'A' + 10,
        _ => c - b'0',
    }
}

fn is_xdigit(c: u8) -> bool {
    c.is_ascii_hexdigit()
}

/// Escape-process one operand per echo.c lines 197-260.
/// Returns (bytes, stop_all) — stop_all set by \c.
fn unescape_arg(s: &[u8], out: &mut Vec<u8>) -> bool {
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        i += 1;
        if c == b'\\' && i < s.len() {
            let mut c = s[i];
            i += 1;
            match c {
                b'a' => c = 7,
                b'b' => c = 8,
                b'c' => return true,
                b'e' => c = 27,
                b'f' => c = 12,
                b'n' => c = b'\n',
                b'r' => c = b'\r',
                b't' => c = b'\t',
                b'v' => c = 11,
                b'x' => {
                    if i >= s.len() || !is_xdigit(s[i]) {
                        // not_an_escape: print '\\' then c ('x')
                        out.push(b'\\');
                        out.push(b'x');
                        continue;
                    }
                    let mut v = hextobin(s[i]);
                    i += 1;
                    if i < s.len() && is_xdigit(s[i]) {
                        v = v * 16 + hextobin(s[i]);
                        i += 1;
                    }
                    c = v;
                }
                b'0'..=b'7' => {
                    // \0NNN: '0' case consumed one octal digit via fallthrough;
                    // \1-\7 start with this digit.  Up to 2 more octal digits.
                    let mut v: u16 = if c == b'0' {
                        // C: c=0; if next is octal, c=*s++ then fallthrough
                        if i < s.len() && (b'0'..=b'7').contains(&s[i]) {
                            let d = s[i];
                            i += 1;
                            (d - b'0') as u16
                        } else {
                            out.push(0);
                            continue;
                        }
                    } else {
                        (c - b'0') as u16
                    };
                    for _ in 0..2 {
                        if i < s.len() && (b'0'..=b'7').contains(&s[i]) {
                            v = v * 8 + (s[i] - b'0') as u16;
                            i += 1;
                        } else {
                            break;
                        }
                    }
                    out.push(v as u8);
                    continue;
                }
                b'\\' => {}
                _ => {
                    out.push(b'\\');
                    out.push(c);
                    continue;
                }
            }
            out.push(c);
        } else {
            out.push(c);
        }
    }
    false
}

/// Render the full echo output for `args` (operands after option scan)
/// into `out`.  `posixly_correct` forces escape interpretation.
pub fn render(
    args: &[Vec<u8>],
    display_return: bool,
    do_v9: bool,
    posixly_correct: bool,
    out: &mut Vec<u8>,
) {
    let v9 = do_v9 || posixly_correct;
    let mut first = true;
    for a in args {
        if !first {
            out.push(b' ');
        }
        first = false;
        if v9 {
            if unescape_arg(a, out) {
                return; // \c: no further output, no newline
            }
        } else {
            out.extend_from_slice(a);
        }
    }
    if display_return {
        out.push(b'\n');
    }
}

/// Whether LC_MESSAGES resolves to an English locale. GNU suppresses
/// the --help "Report any translation bugs" line for en_* locales only.
/// Uses `locale` so invalid locale names fall back to "C" exactly like
/// setlocale(LC_ALL, "").
pub fn lc_messages_is_en() -> bool {
    use std::sync::OnceLock;
    static EN: OnceLock<bool> = OnceLock::new();
    *EN.get_or_init(|| {
        let Ok(out) = std::process::Command::new("locale")
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
        else {
            return false;
        };
        if !out.status.success() {
            return false;
        }
        let s = String::from_utf8_lossy(&out.stdout);
        s.lines().any(|l| {
            l.strip_prefix("LC_MESSAGES=")
                .map(|v| v.trim().trim_matches('"').starts_with("en_"))
                .unwrap_or(false)
        })
    })
}
