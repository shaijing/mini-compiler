use std::collections::HashMap;

use crate::ast::{Expr, Program, Stmt};
use crate::ir::{IR, Instruction, Op, ValueId};

#[derive(Default)]
pub struct Lowering {
    ir: IR,
    next_id: u32,
    symbols: HashMap<String, ValueId>,
}

impl Lowering {
    fn emit(&mut self, op: Op) -> ValueId {
        let id = ValueId(self.next_id);
        self.next_id += 1;

        self.ir.instructions.push(Instruction {
            result: Some(id),
            op,
        });

        id
    }

    fn lower_expr(
        &mut self,
        expr: &Expr,
    ) -> Result<ValueId, String> {
        match expr {
            Expr::Number(v) => {
                Ok(self.emit(Op::Const(*v)))
            }

            Expr::Input => Ok(self.emit(Op::Input)),

            Expr::Var(name) => {
                self.symbols
                    .get(name)
                    .copied()
                    .ok_or_else(|| {
                        format!("Undefined variable: {name}")
                    })
            }

            Expr::Add(a, b) => {
                let lhs = self.lower_expr(a)?;
                let rhs = self.lower_expr(b)?;

                Ok(self.emit(Op::Add(lhs, rhs)))
            }

            Expr::Mul(a, b) => {
                let lhs = self.lower_expr(a)?;
                let rhs = self.lower_expr(b)?;

                Ok(self.emit(Op::Mul(lhs, rhs)))
            }

            Expr::Div(a, b) => {
                let lhs = self.lower_expr(a)?;
                let rhs = self.lower_expr(b)?;

                Ok(self.emit(Op::Div(lhs, rhs)))
            }
        }
    }

    pub fn lower(
        mut self,
        program: &Program,
    ) -> Result<IR, String> {
        for stmt in &program.stmts {
            match stmt {
                Stmt::Let { name, value } => {
                    let id = self.lower_expr(value)?;
                    self.symbols.insert(name.clone(), id);
                }

                Stmt::Print(expr) => {
                    let id = self.lower_expr(expr)?;

                    self.ir.instructions.push(
                        Instruction {
                            result: None,
                            op: Op::Print(id),
                        },
                    );
                }
            }
        }

        Ok(self.ir)
    }
}
