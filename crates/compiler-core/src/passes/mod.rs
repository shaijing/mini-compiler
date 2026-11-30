pub mod constant_folding;
pub mod dce;

use crate::ir::IR;
use crate::verifier::verify;

pub trait Pass {
    fn name(&self) -> &'static str;

    fn run(&self, ir: &mut IR)
        -> Result<(), String>;
}

#[derive(Default)]
pub struct PassManager {
    passes: Vec<Box<dyn Pass>>,
}

impl PassManager {
    pub fn add<P: Pass + 'static>(
        &mut self,
        pass: P,
    ) {
        self.passes.push(Box::new(pass));
    }

    pub fn run(&self, ir: &mut IR)
        -> Result<(), String>
    {
        verify(ir)?;

        for pass in &self.passes {
            println!("Running pass: {}", pass.name());

            pass.run(ir)?;
            verify(ir)?;

            println!("{}", ir);
        }

        Ok(())
    }
}