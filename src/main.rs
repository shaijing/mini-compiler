use mini_compiler::ast::{Expr, Program, Stmt};
use mini_compiler::lowering::Lowering;
use mini_compiler::passes::PassManager;
use mini_compiler::passes::constant_folding::ConstantFolding;
use mini_compiler::passes::dce::DeadCodeElimination;
use mini_compiler::{interpreter, verifier};

fn main() -> Result<(), String> {
    let program = Program {
        stmts: vec![
            // let a = 2 + 3;
            Stmt::Let {
                name: "a".into(),
                value: Expr::Add(Box::new(Expr::Number(2)), Box::new(Expr::Number(3))),
            },
            // let b = a * 4;
            Stmt::Let {
                name: "b".into(),
                value: Expr::Mul(Box::new(Expr::Var("a".into())), Box::new(Expr::Number(4))),
            },
            // let unused = 100 + 200;
            Stmt::Let {
                name: "unused".into(),
                value: Expr::Add(Box::new(Expr::Number(100)), Box::new(Expr::Number(200))),
            },
            // print(b);
            Stmt::Print(Expr::Var("b".into())),
        ],
    };

    // 1. AST -> IR
    let mut ir = Lowering::default().lower(&program)?;

    println!("=== Original IR ===");
    println!("{}", ir);

    // 2. Verify
    verifier::verify(&ir)?;

    // 3. Execute original IR
    let before = interpreter::execute(&ir)?;

    // 4. Optimization
    let mut pm = PassManager::default();

    pm.add(ConstantFolding);
    pm.add(DeadCodeElimination);

    pm.run(&mut ir)?;

    // 5. Execute optimized IR
    let after = interpreter::execute(&ir)?;

    println!("=== Optimized IR ===");
    println!("{}", ir);

    // 6. Compare execution results
    assert_eq!(before, after);

    println!("Result: {:?}", after);

    Ok(())
}
