pub mod ast;
pub mod interpreter;
pub mod ir;
pub mod lowering;
pub mod passes;
pub mod verifier;

use ast::Program;
use ir::IR;
use lowering::Lowering;
use passes::{Pass, constant_folding::ConstantFolding, dce::DeadCodeElimination};

/// Lower and optimize the shared AST from either frontend.
pub fn optimized_ir(program: &Program) -> Result<IR, String> {
    let mut ir = Lowering::default().lower(program)?;
    verifier::verify(&ir)?;
    ConstantFolding.run(&mut ir)?;
    verifier::verify(&ir)?;
    DeadCodeElimination.run(&mut ir)?;
    verifier::verify(&ir)?;
    Ok(ir)
}
