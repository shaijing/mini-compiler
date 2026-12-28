use std::collections::HashMap;

use crate::ir::{IR, Op, ValueId};

/// A rule can replace a definition with an earlier SSA value. Rewrite uses
/// before applying the rule so each replacement already points to a kept ID.
pub(super) fn rewrite(ir: &mut IR, mut rule: impl FnMut(Op, ValueId) -> Option<ValueId>) {
    let mut replacements = HashMap::new();
    ir.instructions.retain_mut(|inst| {
        let resolve = |id: &mut ValueId| {
            if let Some(&replacement) = replacements.get(id) {
                *id = replacement;
            }
        };
        match &mut inst.op {
            Op::Add(a, b) | Op::Mul(a, b) | Op::Div(a, b) => {
                resolve(a);
                resolve(b);
            }
            Op::Print(id) => resolve(id),
            Op::Const(_) | Op::Input => {}
        }

        if let Some(id) = inst.result
            && let Some(replacement) = rule(inst.op, id)
        {
            replacements.insert(id, replacement);
            return false;
        }
        true
    });
}
