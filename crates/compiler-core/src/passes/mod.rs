pub mod algebraic;
pub mod constant_folding;
pub mod cse;
pub mod dce;
mod rewrite;

use crate::ir::IR;
use crate::verifier::verify;

pub trait Pass {
    fn name(&self) -> &'static str;

    fn run(&self, ir: &mut IR) -> Result<(), String>;
}

#[derive(Default)]
pub struct PassManager {
    passes: Vec<Box<dyn Pass>>,
}

impl PassManager {
    pub fn standard() -> Self {
        let mut pm = Self::default();
        pm.add(constant_folding::ConstantFolding);
        pm.add(algebraic::AlgebraicSimplification);
        pm.add(cse::CommonSubexpressionElimination);
        pm.add(dce::DeadCodeElimination);
        pm
    }

    pub fn add<P: Pass + 'static>(&mut self, pass: P) {
        self.passes.push(Box::new(pass));
    }

    pub fn run(&self, ir: &mut IR) -> Result<(), String> {
        self.run_with(ir, |name, ir| println!("Running pass: {name}\n{ir}"))
    }

    pub fn run_with(&self, ir: &mut IR, mut after: impl FnMut(&str, &IR)) -> Result<(), String> {
        verify(ir)?;
        for pass in &self.passes {
            pass.run(ir)?;
            verify(ir)?;
            after(pass.name(), ir);
        }
        Ok(())
    }
}
