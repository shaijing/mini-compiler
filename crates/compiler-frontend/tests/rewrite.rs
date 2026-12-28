use compiler_core::interpreter::execute_with_inputs;
use compiler_core::ir::{IR, Op};
use compiler_core::lowering::Lowering;
use compiler_core::passes::Pass;
use compiler_core::passes::algebraic::AlgebraicSimplification;
use compiler_core::passes::constant_folding::ConstantFolding;
use compiler_core::passes::cse::CommonSubexpressionElimination;
use compiler_core::{optimized_ir, verifier};
use compiler_frontend::parse;

fn lower(source: &str) -> IR {
    Lowering::default().lower(&parse(source).unwrap()).unwrap()
}

#[test]
fn algebraic_rules_work_without_constant_folding() {
    let mut ir = lower(
        "let x = input();
         let a = 0 + (x + 0);
         let b = 1 * (a * 1);
         print(b / 1);
         print(x * 0);
         print(0 * x);
         print(2 + 3);",
    );
    AlgebraicSimplification.run(&mut ir).unwrap();
    verifier::verify(&ir).unwrap();

    let ops: Vec<_> = ir.instructions.iter().map(|i| i.op).collect();
    assert!(!ops.iter().any(|op| matches!(op, Op::Mul(..) | Op::Div(..))));
    // The unrelated constant expression is still an add.
    assert_eq!(ops.iter().filter(|op| matches!(op, Op::Add(..))).count(), 1);
    for x in [i64::MIN, -7, 0, 1, i64::MAX] {
        assert_eq!(execute_with_inputs(&ir, &[x]).unwrap(), [x, 0, 0, 5]);
    }
}

#[test]
fn cse_reuses_commuted_and_nested_expressions_across_prints() {
    let mut ir = lower(
        "let x = input();
         let y = input();
         print((x + 2) * y);
         print(y * (2 + x));
         print((x + 2) * y);
         print(x * 2);",
    );
    CommonSubexpressionElimination.run(&mut ir).unwrap();
    verifier::verify(&ir).unwrap();
    assert_eq!(
        ir.to_string(),
        "%0 = input\n%1 = input\n%2 = const 2\n%3 = add %0, %2\n%4 = mul %3, %1\n\
         print %4\nprint %4\nprint %4\n%12 = mul %0, %2\nprint %12\n"
    );
    assert_eq!(execute_with_inputs(&ir, &[3, 4]).unwrap(), [20, 20, 20, 6]);
}

#[test]
fn runtime_example_distinguishes_each_pass() {
    let program = parse(include_str!("../examples/rewrite.mini")).unwrap();
    let raw = Lowering::default().lower(&program).unwrap();
    let mut ir = raw.clone();
    ConstantFolding.run(&mut ir).unwrap();
    assert_eq!(ir.to_string(), raw.to_string());
    AlgebraicSimplification.run(&mut ir).unwrap();
    verifier::verify(&ir).unwrap();
    assert_eq!(ir.instructions.len(), 9);
    CommonSubexpressionElimination.run(&mut ir).unwrap();
    verifier::verify(&ir).unwrap();
    assert_eq!(ir.instructions.len(), 8);

    let optimized = optimized_ir(&program).unwrap();
    assert_eq!(
        optimized.to_string(),
        "%0 = input\n%1 = input\n%6 = add %0, %1\n%8 = mul %6, %6\nprint %8\nprint %6\n"
    );
    for inputs in [[3, 4], [-4, 8], [i64::MAX, 1]] {
        let expected = execute_with_inputs(&raw, &inputs).unwrap();
        assert_eq!(execute_with_inputs(&optimized, &inputs).unwrap(), expected);
    }
}

#[test]
fn rewrites_preserve_reads_and_division_errors_even_if_multiplied_by_zero() {
    let program = parse(
        "let unused = input() * 0;
         let x = input();
         print((x / x) * 0);
         print(0 / x);
         print(x);",
    )
    .unwrap();
    let ir = optimized_ir(&program).unwrap();
    // Both x / x and 0 / x can fail. The first must survive a dead result.
    assert_eq!(
        ir.instructions
            .iter()
            .filter(|i| matches!(i.op, Op::Div(..)))
            .count(),
        2
    );
    assert_eq!(execute_with_inputs(&ir, &[1, 7]).unwrap(), [0, 0, 7]);
    assert_eq!(execute_with_inputs(&ir, &[1]).unwrap_err(), "missing input");
    assert_eq!(
        execute_with_inputs(&ir, &[1, 0]).unwrap_err(),
        "division by zero"
    );
}
