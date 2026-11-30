use std::collections::HashMap;

use crate::ir::{IR, Op, ValueId};
use super::Pass;

pub struct ConstantFolding;

impl Pass for ConstantFolding {
    fn name(&self) -> &'static str {
        "constant-folding"
    }

    fn run(&self, ir: &mut IR)
        -> Result<(), String>
    {
        let mut constants =
            HashMap::<ValueId, i64>::new();

        for inst in &mut ir.instructions {
            let folded = match &inst.op {
                Op::Const(v) => Some(*v),

                Op::Add(a, b) => {
                    constants.get(a)
                        .zip(constants.get(b))
                        .map(|(a, b)| a.wrapping_add(*b))
                }

                Op::Mul(a, b) => {
                    constants.get(a)
                        .zip(constants.get(b))
                        .map(|(a, b)| a.wrapping_mul(*b))
                }

                Op::Print(_) => None,
            };

            if let (Some(id), Some(value)) =
                (inst.result, folded)
            {
                inst.op = Op::Const(value);
                constants.insert(id, value);
            }
        }

        Ok(())
    }
}