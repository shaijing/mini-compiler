use std::path::PathBuf;
use std::process::ExitCode;
use std::{env, fs};

use compiler_llvm::compile_executable;

const USAGE: &str = "Usage: mini-compiler <input.mini> [-o <executable>] (default: a.out)";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut args = env::args_os().skip(1);
    let mut input = None;
    let mut output = None;
    while let Some(arg) = args.next() {
        if arg == "-h" || arg == "--help" {
            println!("{USAGE}");
            return Ok(());
        } else if arg == "-o" && output.is_none() {
            output = Some(PathBuf::from(args.next().ok_or(USAGE)?));
        } else if input.is_none() && !arg.as_encoded_bytes().starts_with(b"-") {
            input = Some(PathBuf::from(arg));
        } else {
            return Err(USAGE.into());
        }
    }

    let input = input.ok_or(USAGE)?;
    let output = output.unwrap_or_else(|| PathBuf::from("a.out"));
    let source = fs::read_to_string(&input).map_err(|e| format!("{}: {e}", input.display()))?;
    if let (Ok(src), Ok(dst)) = (input.canonicalize(), output.canonicalize())
        && src == dst
    {
        return Err("input and output must be different files".into());
    }

    let program = compiler_frontend::parse(&source).map_err(|diagnostics| {
        diagnostics
            .iter()
            .map(|diagnostic| format!("{}:{}", input.display(), diagnostic.render(&source)))
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    let ir = compiler_core::optimized_ir(&program)
        .map_err(|error| format!("{}: {error}", input.display()))?;
    compile_executable(&ir, &output).map_err(|e| format!("{}: {e}", output.display()))
}
