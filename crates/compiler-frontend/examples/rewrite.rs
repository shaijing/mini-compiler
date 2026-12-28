use compiler_core::interpreter::execute_with_inputs;
use compiler_core::lowering::Lowering;
use compiler_core::passes::PassManager;

fn main() -> Result<(), String> {
    let source = include_str!("rewrite.mini");
    let program = compiler_frontend::parse(source).map_err(|diagnostics| {
        diagnostics
            .iter()
            .map(|d| d.render(source))
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    let original = Lowering::default().lower(&program)?;
    println!("Original IR:\n{original}");

    let mut optimized = original.clone();
    PassManager::standard().run(&mut optimized)?;

    // Only supply the inputs after the optimization pipeline has finished.
    for inputs in [[3, 4], [-2, 5], [i64::MAX, 1]] {
        let expected = execute_with_inputs(&original, &inputs)?;
        let actual = execute_with_inputs(&optimized, &inputs)?;
        assert_eq!(actual, expected);
        println!("{inputs:?} -> {actual:?}");
    }
    Ok(())
}
