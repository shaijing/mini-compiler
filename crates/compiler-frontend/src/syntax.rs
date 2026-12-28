use compiler_core::ast::{Expr, Program, Stmt};
use tree_sitter::Node;

use crate::Diagnostic;

/// Syntax errors are reported separately. Only lower complete statements so
/// that recovery in one statement does not discard later, well-formed ones.
pub(crate) fn lower(source: &str, root: Node<'_>, diagnostics: &mut Vec<Diagnostic>) -> Program {
    let mut stmts = Vec::new();
    let mut cursor = root.walk();
    for node in root.named_children(&mut cursor) {
        if node.has_error() {
            continue;
        }
        let value = || expression(source, field(node, "value"));
        let statement = match node.kind() {
            "let_statement" => value().map(|value| Stmt::Let {
                name: source[field(node, "name").byte_range()].to_owned(),
                value,
            }),
            "print_statement" => value().map(Stmt::Print),
            _ => continue, // Comments and fragments in a recovered tree.
        };
        match statement {
            Ok(stmt) => stmts.push(stmt),
            Err(error) => diagnostics.push(error),
        }
    }
    Program { stmts }
}

// All fields used here are mandatory in error-free tree-sitter-mini nodes.
fn field<'tree>(node: Node<'tree>, name: &str) -> Node<'tree> {
    node.child_by_field_name(name)
        .expect("missing required field")
}

fn expression(source: &str, node: Node<'_>) -> Result<Expr, Diagnostic> {
    match node.kind() {
        "identifier" => Ok(Expr::Var(source[node.byte_range()].to_owned())),
        "input_expression" => Ok(Expr::Input),
        "parenthesized_expression" => expression(source, field(node, "value")),
        "integer" | "negative_integer" => {
            let negative = node.kind() == "negative_integer";
            let literal = if negative { field(node, "value") } else { node };
            integer(&source[literal.byte_range()], negative)
                .map(Expr::Number)
                .map_err(|_| Diagnostic::invalid(literal, "expected an i64 integer literal"))
        }
        "binary_expression" => {
            let left = Box::new(expression(source, field(node, "left"))?);
            let right = Box::new(expression(source, field(node, "right"))?);
            Ok(match field(node, "operator").kind() {
                "+" => Expr::Add(left, right),
                "*" => Expr::Mul(left, right),
                "/" => Expr::Div(left, right),
                op => unreachable!("unknown operator {op}"),
            })
        }
        _ => unreachable!("unknown expression {}", node.kind()),
    }
}

// Parse the sign together with the digits so i64::MIN fits.
fn integer(text: &str, negative: bool) -> Result<i64, std::num::ParseIntError> {
    let text = text.strip_suffix("i64").unwrap_or(text);
    let (digits, radix) = match text.as_bytes() {
        [b'0', b'x', ..] => (&text[2..], 16),
        [b'0', b'o', ..] => (&text[2..], 8),
        [b'0', b'b', ..] => (&text[2..], 2),
        _ => (text, 10),
    };
    let mut digits = digits.replace('_', "");
    if negative {
        digits.insert(0, '-');
    }
    i64::from_str_radix(&digits, radix)
}
