use std::collections::HashMap;

use super::{Pass, rewrite::rewrite};
use crate::ir::{IR, Op};

pub struct AlgebraicSimplification;

impl Pass for AlgebraicSimplification {
    fn name(&self) -> &'static str {
        "algebraic-simplification"
    }

    fn run(&self, ir: &mut IR) -> Result<(), String> {
        let mut constants = HashMap::new();
        rewrite(ir, |op, id| match op {
            Op::Const(n) => {
                constants.insert(id, n);
                None
            }
            Op::Add(a, b) if constants.get(&a) == Some(&0) => Some(b),
            Op::Add(a, b) if constants.get(&b) == Some(&0) => Some(a),
            Op::Mul(a, b) if constants.get(&a) == Some(&1) => Some(b),
            Op::Mul(a, b) | Op::Div(a, b) if constants.get(&b) == Some(&1) => Some(a),
            // Reuse the zero operand. DCE must still preserve reads and failing divisions.
            Op::Mul(a, _) if constants.get(&a) == Some(&0) => Some(a),
            Op::Mul(_, b) if constants.get(&b) == Some(&0) => Some(b),
            _ => None,
        });
        Ok(())
    }
}
