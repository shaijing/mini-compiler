use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use compiler_core::interpreter;
use compiler_core::ir::{IR, Instruction, Op, ValueId};
use compiler_core::lowering::Lowering;
use compiler_core::optimized_ir;
use compiler_frontend::parse;
use compiler_llvm::compile_executable;

fn run(executable: &Path) -> String {
    let result = Command::new(executable).output().unwrap();
    assert!(result.status.success(), "{result:?}");
    String::from_utf8(result.stdout).unwrap()
}

fn run_with_stdin(executable: &Path, input: &str) -> Output {
    let mut child = Command::new(executable)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn native_rewrites_preserve_runtime_inputs_and_output_order() {
    let program = parse(include_str!(
        "../../compiler-frontend/examples/rewrite.mini"
    ))
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("rewrite");
    let raw = Lowering::default().lower(&program).unwrap();
    for ir in [raw, optimized_ir(&program).unwrap()] {
        compile_executable(&ir, &exe).unwrap();
        for (input, expected) in [("3 4\n", "49\n7\n"), (" -2\n+5", "9\n3\n")] {
            let output = run_with_stdin(&exe, input);
            assert!(output.status.success());
            assert_eq!(output.stdout, expected.as_bytes());
        }
    }
}

#[test]
fn native_input_and_dynamic_division_check_boundaries() {
    let program = parse("let x = input(); let y = input(); print(x / y);").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("divide");
    compile_executable(&optimized_ir(&program).unwrap(), &exe).unwrap();
    let result = run_with_stdin(&exe, "-9223372036854775808 -1");
    assert!(result.status.success());
    assert_eq!(result.stdout, b"-9223372036854775808\n");
    for input in ["7 0", "7", "x 1", "9223372036854775808 1"] {
        let output = run_with_stdin(&exe, input);
        assert_eq!(output.status.code(), Some(1), "{input}");
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn print_formats_zero_signs_and_i64_limits() {
    let input = parse(
        "print(0); print(-1); print(10); print(-100);
         print(-9223372036854775808); print(9223372036854775807);",
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("print");
    compile_executable(&optimized_ir(&input).unwrap(), &exe).unwrap();
    assert_eq!(
        run(&exe),
        "0\n-1\n10\n-100\n-9223372036854775808\n9223372036854775807\n"
    );
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn print_exits_with_error_if_stdout_is_read_only() {
    let input = parse("print(1);").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("print");
    compile_executable(&optimized_ir(&input).unwrap(), &exe).unwrap();
    let read_only = fs::File::open(&exe).unwrap();
    let status = Command::new(&exe).stdout(read_only).status().unwrap();
    assert_eq!(status.code(), Some(1));
}

#[test]
fn native_arithmetic_matches_interpreter_before_and_after_optimization() {
    let program = parse(
        "let unused = 3;
         let x = 9223372036854775807;
         print(x + 1);
         print(x * 2);
         let x = (x + 1) * -1;
         print(x);
         print(x / (2 / -2));
         print(-17 / (10 / 3));
         print(23 / 5 * 3);
         print(-3 + 2 * 5);",
    )
    .unwrap();
    let original = Lowering::default().lower(&program).unwrap();
    let expected: String = interpreter::execute(&original)
        .unwrap()
        .iter()
        .map(|n| format!("{n}\n"))
        .collect();
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("test");
    for ir in [original, optimized_ir(&program).unwrap()] {
        compile_executable(&ir, &exe).unwrap();
        assert_eq!(run(&exe), expected);
    }
}

#[test]
fn unoptimized_division_by_zero_is_rejected_before_linking() {
    let program = parse("print(7 / (1 / 2));").unwrap();
    let ir = Lowering::default().lower(&program).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("test");
    let error = compile_executable(&ir, &exe).unwrap_err();
    assert_eq!(error.to_string(), "division by zero");
    assert!(!exe.exists());
}

#[test]
fn invalid_ir_is_rejected_before_linking() {
    let ir = IR {
        instructions: vec![Instruction {
            result: None,
            op: Op::Print(ValueId(9)),
        }],
    };
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("test");
    let error = compile_executable(&ir, &exe).unwrap_err();
    assert!(error.to_string().contains("Undefined operand: %9"));
    assert!(!exe.exists());
}

#[test]
fn cli_compiles_example_and_empty_program() {
    let dir = tempfile::tempdir().unwrap();
    let compile = |args: &[&str]| {
        let result = Command::new(env!("CARGO_BIN_EXE_mini-compiler"))
            .current_dir(dir.path())
            .args(args)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
    };

    fs::write(
        dir.path().join("example.mini"),
        include_str!("../examples/compute.mini"),
    )
    .unwrap();
    compile(&["example.mini", "-o", "my program"]);
    assert_eq!(run(&dir.path().join("my program")), "20\n42\n");

    fs::write(dir.path().join("empty.mini"), "").unwrap();
    compile(&["empty.mini"]);
    assert_eq!(run(&dir.path().join("a.out")), "");
}

#[test]
fn cli_reports_source_location_and_preserves_output_on_failure() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("bad.mini");
    let output = dir.path().join("a.out");
    fs::write(&input, "let x = 1;\nprint(y);").unwrap();
    fs::write(&output, "previous").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_mini-compiler"))
        .current_dir(dir.path())
        .arg("bad.mini")
        .output()
        .unwrap();
    assert!(!result.status.success());
    let message = String::from_utf8_lossy(&result.stderr);
    assert!(
        message.contains("bad.mini:2:7: Undefined variable: y"),
        "{message}"
    );
    assert_eq!(fs::read_to_string(output).unwrap(), "previous");
}

#[test]
fn failed_link_preserves_existing_output_and_cleans_up() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("example.mini"), "print(42);").unwrap();
    fs::write(dir.path().join("a.out"), "previous").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_mini-compiler"))
        .current_dir(dir.path())
        .env("CC", dir.path().join("missing-cc"))
        .arg("example.mini")
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("missing-cc"));
    assert_eq!(
        fs::read_to_string(dir.path().join("a.out")).unwrap(),
        "previous"
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}
