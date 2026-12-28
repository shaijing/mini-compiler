use std::collections::HashMap;

use crate::ir::{IR, Op, ValueId, divide};
use crate::verifier::verify;

pub fn execute(ir: &IR)
    -> Result<Vec<i64>, String>
{
    verify(ir)?;

    let mut values =
        HashMap::<ValueId, i64>::new();

    let mut outputs = Vec::new();

    for inst in &ir.instructions {
        let result = match &inst.op {
            Op::Const(v) => Some(*v),

            Op::Add(a, b) => {
                Some(values[a].wrapping_add(values[b]))
            }

            Op::Mul(a, b) => {
                Some(values[a].wrapping_mul(values[b]))
            }

            Op::Div(a, b) => Some(divide(values[a], values[b])?),

            Op::Print(v) => {
                outputs.push(values[v]);
                None
            }
        };

        if let (Some(id), Some(value)) =
            (inst.result, result)
        {
            values.insert(id, value);
        }
    }

    Ok(outputs)
}
