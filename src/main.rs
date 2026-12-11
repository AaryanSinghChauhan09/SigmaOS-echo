#![forbid(unsafe_code)]
use sigmaos_echo::render;
use std::env;
use std::io::{self, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "--version") {
        if args.iter().any(|a| a == "--help") {
            println!("Usage: echo [SHORT-OPTION]... [STRING]...\n  or:  echo LONG-OPTION\n\nEcho the STRING(s) to standard output.\n\n  -n             do not output the trailing newline\n  -e             enable interpretation of backslash escapes\n  -E             disable interpretation of backslash escapes (default)\n      --help        display this help and exit\n      --version     output version information and exit\n\nIf -e is in effect, the following sequences are recognized:\\n\\t\\r\\a\\b\\f\\v\\\\\\?\\0NNN \\xHH\nNOTE: your shell may have its own version of echo");
        } else {
            println!("echo (SigmaOS) 0.1.0\nLicense GPLv3+: GNU GPL version 3 or later.\nThis is free software: you are free to change and redistribute it.\nThere is NO WARRANTY, to the extent permitted by law.\n\nWritten by Brian Fox and Chet Ramey.");
        }
        return ExitCode::SUCCESS;
    }
    let stdout = io::stdout();
    let mut w = stdout.lock();
    match render(&args, &mut w) {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            let _ = writeln!(io::stderr(), "echo: write error: {e}");
            ExitCode::from(1)
        }
    }
}
