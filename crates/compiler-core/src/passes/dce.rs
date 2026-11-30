use std::collections::HashSet;

use crate::ir::{IR, ValueId};
use super::Pass;

pub struct DeadCodeElimination;

impl Pass for DeadCodeElimination {
    fn name(&self) -> &'static str {
        "dead-code-elimination"
    }

    fn run(&self, ir: &mut IR)
        -> Result<(), String>
    {
        let mut live = HashSet::<ValueId>::new();
        let mut kept = Vec::new();

        for inst in ir.instructions.iter().rev() {
            let needed = inst.op.has_side_effect()
                || inst.result
                    .is_some_and(|id| live.contains(&id));

            if needed {
                for operand in inst.op.operands() {
                    live.insert(operand);
                }

                kept.push(inst.clone());
            }
        }

        kept.reverse();
        ir.instructions = kept;

        Ok(())
    }
}