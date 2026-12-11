//! echo — display arguments, optionally interpreting backslash escapes.
#![forbid(unsafe_code)]

/// Options extracted from leading operands (GNU echo rules).
#[derive(Debug, Default)]
pub struct Opts {
    pub newline: bool,
    pub escapes: bool,
}

/// Parse leading -n/-e/-E operands. `--` is NOT special to echo; it is a
/// literal operand that stops option scanning like any other string.
pub fn parse_opts(args: &[String]) -> (Opts, &[String]) {
    let mut o = Opts {
        newline: true,
        escapes: false,
    };
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        // An operand is an option iff it is '-' followed by one or more
        // of 'n', 'e', 'E' only (e.g. -n, -eE, -nee are all options).
        let is_opt = a.len() > 1
            && a.starts_with('-')
            && a[1..].chars().all(|c| matches!(c, 'n' | 'e' | 'E'));
        if !is_opt {
            break;
        }
        for c in a[1..].chars() {
            match c {
                'n' => o.newline = false,
                'e' => o.escapes = true,
                'E' => o.escapes = false,
                _ => unreachable!(),
            }
        }
        i += 1;
    }
    (o, &args[i..])
}

/// Interpret backslash escapes; `stop` set when `\c` truncates output.
fn unescape_tracked(s: &str, stop: &mut bool) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'\\' || i + 1 >= b.len() {
            out.push(b[i]);
            i += 1;
            continue;
        }
        i += 1;
        match b[i] {
            b'c' => {
                *stop = true;
                return out;
            }
            b'a' => {
                out.push(7);
                i += 1;
            }
            b'b' => {
                out.push(8);
                i += 1;
            }
            b'e' | b'E' => {
                out.push(27);
                i += 1;
            }
            b'f' => {
                out.push(12);
                i += 1;
            }
            b'n' => {
                out.push(b'\n');
                i += 1;
            }
            b'r' => {
                out.push(b'\r');
                i += 1;
            }
            b't' => {
                out.push(b'\t');
                i += 1;
            }
            b'v' => {
                out.push(11);
                i += 1;
            }
            b'\\' => {
                out.push(b'\\');
                i += 1;
            }
            b'0'..=b'7' => {
                // \0NNN: '0' then up to 3 octal digits; \NNN (N=1-7): up to 3 digits.
                let lead_zero = b[i] == b'0';
                let mut val: u32 = 0;
                let mut n = 0;
                let max = if lead_zero { 4 } else { 3 };
                while n < max && i < b.len() && (b'0'..=b'7').contains(&b[i]) {
                    val = val * 8 + (b[i] - b'0') as u32;
                    i += 1;
                    n += 1;
                }
                out.push(val as u8);
            }
            b'x' => {
                i += 1;
                let mut val: u32 = 0;
                let mut n = 0;
                while n < 2 && i < b.len() && b[i].is_ascii_hexdigit() {
                    val = val * 16 + (b[i] as char).to_digit(16).unwrap();
                    i += 1;
                    n += 1;
                }
                if n == 0 {
                    out.push(b'\\');
                    out.push(b'x');
                } else {
                    out.push(val as u8);
                }
            }
            _ => {
                out.push(b'\\');
                out.push(b[i]);
                i += 1;
            }
        }
    }
    out
}

/// Render echo output for `args` into `out`. Returns bytes written.
pub fn render(args: &[String], out: &mut dyn std::io::Write) -> std::io::Result<usize> {
    let (opts, rest) = parse_opts(args);
    let mut data = Vec::new();
    let mut stop = false;
    for (idx, a) in rest.iter().enumerate() {
        if stop {
            break;
        }
        if idx > 0 {
            data.push(b' ');
        }
        if opts.escapes {
            data.extend_from_slice(&unescape_tracked(a, &mut stop));
        } else {
            data.extend_from_slice(a.as_bytes());
        }
    }
    if opts.newline && !stop {
        data.push(b'\n');
    }
    out.write_all(&data)?;
    out.flush()?;
    Ok(data.len())
}

/// Interpret backslash escapes in `s` (public helper for tests).
pub fn unescape(s: &str) -> Vec<u8> {
    unescape_tracked(s, &mut false)
}
