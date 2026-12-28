use std::collections::HashMap;

use super::{Pass, rewrite::rewrite};
use crate::ir::{IR, Op};

pub struct CommonSubexpressionElimination;

impl Pass for CommonSubexpressionElimination {
    fn name(&self) -> &'static str {
        "common-subexpression-elimination"
    }

    fn run(&self, ir: &mut IR) -> Result<(), String> {
        let mut seen = HashMap::new();
        rewrite(ir, |op, id| {
            if op.has_side_effect() {
                return None;
            }
            // Only the lookup key is normalized. Keep the original instruction.
            let key = match op {
                Op::Add(a, b) if a.0 > b.0 => Op::Add(b, a),
                Op::Mul(a, b) if a.0 > b.0 => Op::Mul(b, a),
                _ => op,
            };
            let first = *seen.entry(key).or_insert(id);
            (first != id).then_some(first)
        });
        Ok(())
    }
}
