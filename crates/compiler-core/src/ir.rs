use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ValueId(pub u32);

impl fmt::Display for ValueId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>)
        -> fmt::Result
    {
        write!(f, "%{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Op {
    Const(i64),
    Input,
    Add(ValueId, ValueId),
    Mul(ValueId, ValueId),
    Div(ValueId, ValueId),
    Print(ValueId),
}

impl Op {
    pub fn operands(&self) -> Vec<ValueId> {
        match self {
            Op::Const(_) | Op::Input => vec![],
            Op::Add(a, b) | Op::Mul(a, b) | Op::Div(a, b) => {
                vec![*a, *b]
            }
            Op::Print(v) => vec![*v],
        }
    }

    pub fn has_side_effect(&self) -> bool {
        // A division can fail even when its result is unused.
        matches!(self, Op::Input | Op::Print(_) | Op::Div(..))
    }
}

pub(crate) fn divide(lhs: i64, rhs: i64) -> Result<i64, String> {
    if rhs == 0 {
        return Err("division by zero".into());
    }
    Ok(lhs.wrapping_div(rhs))
}

#[derive(Debug, Clone)]
pub struct Instruction {
    pub result: Option<ValueId>,
    pub op: Op,
}

#[derive(Debug, Default, Clone)]
pub struct IR {
    pub instructions: Vec<Instruction>,
}

impl fmt::Display for IR {
    fn fmt(&self, f: &mut fmt::Formatter<'_>)
        -> fmt::Result
    {
        for inst in &self.instructions {
            if let Some(result) = inst.result {
                write!(f, "{} = ", result)?;
            }

            match &inst.op {
                Op::Input => writeln!(f, "input")?,
                Op::Const(v) => {
                    writeln!(f, "const {}", v)?;
                }
                Op::Add(a, b) => {
                    writeln!(f, "add {}, {}", a, b)?;
                }
                Op::Mul(a, b) => {
                    writeln!(f, "mul {}, {}", a, b)?;
                }
                Op::Div(a, b) => {
                    writeln!(f, "div {}, {}", a, b)?;
                }
                Op::Print(v) => {
                    writeln!(f, "print {}", v)?;
                }
            }
        }

        Ok(())
    }
}
