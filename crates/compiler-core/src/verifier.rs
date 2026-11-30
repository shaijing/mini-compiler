use std::collections::HashSet;
use crate::ir::{IR, Op};

pub fn verify(ir: &IR) -> Result<(), String> {
    let mut defined = HashSet::new();

    for inst in &ir.instructions {
        for operand in inst.op.operands() {
            if !defined.contains(&operand) {
                return Err(format!(
                    "Undefined operand: {}",
                    operand
                ));
            }
        }

        match (&inst.op, inst.result) {
            (Op::Print(_), None) => {}

            (Op::Print(_), Some(_)) => {
                return Err(
                    "Print cannot have a result".into()
                );
            }

            (_, Some(result)) => {
                if !defined.insert(result) {
                    return Err(format!(
                        "Duplicate SSA value: {}",
                        result
                    ));
                }
            }

            (_, None) => {
                return Err(
                    "Operation requires a result".into()
                );
            }
        }
    }

    Ok(())
}