pub mod ast;
pub mod interpreter;
pub mod ir;
pub mod lowering;
pub mod passes;
pub mod verifier;

use ast::Program;
use ir::IR;
use lowering::Lowering;
use passes::PassManager;

/// Lower and optimize the shared AST from either frontend.
pub fn optimized_ir(program: &Program) -> Result<IR, String> {
    let mut ir = Lowering::default().lower(program)?;
    PassManager::standard().run_with(&mut ir, |_, _| {})?;
    Ok(ir)
}
