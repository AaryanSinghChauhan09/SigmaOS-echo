// SPDX-License-Identifier: GPL-3.0-or-later
//! echo — display arguments (faithful port of GNU echo.c).

#![forbid(unsafe_code)]

use sigmaos_echo::{render, scan_options};
use std::env;
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::process::ExitCode;
use std::sync::OnceLock;

static PROG: OnceLock<Vec<u8>> = OnceLock::new();

fn prog() -> &'static [u8] {
    PROG.get().map(|v| v.as_slice()).unwrap_or(b"echo")
}

fn usage_full() -> Vec<u8> {
    let p = prog();
    let mut v = Vec::new();
    v.extend_from_slice(b"Usage: ");
    v.extend_from_slice(p);
    v.extend_from_slice(b" [SHORT-OPTION]... [STRING]...\n  or:  ");
    v.extend_from_slice(p);
    v.extend_from_slice(b" LONG-OPTION\n");
    v.extend_from_slice(
        br#"Echo the STRING(s) to standard output.

  -n             do not output the trailing newline
  -e             enable interpretation of backslash escapes
  -E             disable interpretation of backslash escapes (default)
      --help        display this help and exit
      --version     output version information and exit

If -e is in effect, the following sequences are recognized:

  \\      backslash
  \a      alert (BEL)
  \b      backspace
  \c      produce no further output
  \e      escape
  \f      form feed
  \n      new line
  \r      carriage return
  \t      horizontal tab
  \v      vertical tab
  \0NNN   byte with octal value NNN (1 to 3 digits)
  \xHH    byte with hexadecimal value HH (1 to 2 digits)

NOTE: your shell may have its own version of echo, which usually supersedes
the version described here.  Please refer to your shell's documentation
for details about the options it supports.

NOTE: printf(1) is a preferred alternative,
which does not have issues outputting option-like strings.

GNU coreutils online help: <https://www.gnu.org/software/coreutils/>
Full documentation <https://www.gnu.org/software/coreutils/echo>
or available locally via: info '(coreutils) echo invocation'
"#,
    );
    with_translation_note_bytes(v)
}

/// emit_ancillary_info translation-bugs note placement.
fn with_translation_note_bytes(mut out: Vec<u8>) -> Vec<u8> {
    if !sigmaos_echo::lc_messages_is_en() {
        let marker = b"\nFull documentation";
        if let Some(i) = out.windows(marker.len()).position(|w| w == marker) {
            let tail = out.split_off(i + 1);
            out.extend_from_slice(
                b"Report any translation bugs to <https://translationproject.org/team/>\n",
            );
            out.extend_from_slice(&tail);
        }
    }
    out
}

fn version_text() -> &'static [u8] {
    b"echo (GNU coreutils) 9.4\n\
Copyright (C) 2023 Free Software Foundation, Inc.\n\
License GPLv3+: GNU GPL version 3 or later <https://gnu.org/licenses/gpl.html>.\n\
This is free software: you are free to change and redistribute it.\n\
There is NO WARRANTY, to the extent permitted by law.\n\
\n\
Written by Brian Fox and Chet Ramey.\n"
}

fn main() -> ExitCode {
    let argv: Vec<Vec<u8>> = env::args_os().map(|s| s.as_bytes().to_vec()).collect();
    let _ = PROG.set(if argv.is_empty() {
        b"echo".to_vec()
    } else {
        argv[0].clone()
    });
    let args: Vec<Vec<u8>> = argv.iter().skip(1).cloned().collect();

    // !!getenv("POSIXLY_CORRECT"): presence (even empty) counts.
    let posixly_correct = env::var_os("POSIXLY_CORRECT").is_some();
    // C: 1 < argc counts argv[0], so a lone "-n" operand suffices.
    let allow_options =
        !posixly_correct || args.first().map(|a| a.as_slice()) == Some(b"-n".as_slice());

    // --help/--version honored only as sole operand, direct parse.
    if allow_options && args.len() == 1 {
        if args[0] == b"--help" {
            let _ = io::stdout().write_all(&usage_full());
            return ExitCode::SUCCESS;
        }
        if args[0] == b"--version" {
            let _ = io::stdout().write_all(version_text());
            return ExitCode::SUCCESS;
        }
    }

    let (display_return, do_v9, operands) = if allow_options {
        let scan = scan_options(&args);
        (scan.display_return, scan.do_v9, &args[scan.first_operand..])
    } else {
        (true, false, &args[..])
    };

    let mut out = Vec::new();
    render(operands, display_return, do_v9, posixly_correct, &mut out);
    let stdout = io::stdout();
    let mut w = stdout.lock();
    if w.write_all(&out).and_then(|_| w.flush()).is_err() {
        let e = io::Error::last_os_error();
        let mut m = prog().to_vec();
        m.extend_from_slice(b": write error: ");
        let s = e.to_string();
        match s.rfind(" (os error") {
            Some(i) => m.extend_from_slice(&s.as_bytes()[..i]),
            None => m.extend_from_slice(s.as_bytes()),
        }
        m.push(b'\n');
        let _ = io::stderr().write_all(&m);
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}
