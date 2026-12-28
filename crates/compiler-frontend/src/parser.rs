use std::collections::HashSet;

use compiler_core::ast::{Expr, Program, Stmt};

use crate::error;
use crate::lexer::{Kind, Token, tokenize};

/// Parse a .mini source file into the shared AST. Diagnostics start with line:column.
pub fn parse(source: &str) -> Result<Program, String> {
    let tokens = tokenize(source)?;
    let mut parser = Parser {
        source,
        tokens: &tokens,
        bindings: HashSet::new(),
    };
    let mut stmts = Vec::new();
    while parser.current() != Kind::Eof {
        stmts.push(parser.statement()?);
        parser.expect(Kind::Semicolon, "expected `;`")?;
    }
    Ok(Program { stmts })
}

struct Parser<'a> {
    source: &'a str,
    tokens: &'a [Token<'a>],
    bindings: HashSet<&'a str>,
}

impl<'a> Parser<'a> {
    fn current(&self) -> Kind<'a> {
        self.tokens[0].kind
    }

    fn error(&self, message: &str) -> String {
        error(self.source, self.tokens[0].offset, message)
    }

    fn advance(&mut self) {
        self.tokens = &self.tokens[1..];
    }

    fn eat(&mut self, kind: Kind) -> bool {
        if self.current() != kind {
            return false;
        }
        self.advance();
        true
    }

    fn expect(&mut self, kind: Kind, message: &str) -> Result<(), String> {
        if self.eat(kind) {
            Ok(())
        } else {
            Err(self.error(message))
        }
    }

    fn statement(&mut self) -> Result<Stmt, String> {
        if self.eat(Kind::Let) {
            let Kind::Ident(name) = self.current() else {
                return Err(self.error("expected a variable name"));
            };
            self.advance();
            self.expect(Kind::Equal, "expected `=`")?;
            let value = self.expression()?;
            self.bindings.insert(name);
            Ok(Stmt::Let {
                name: name.to_owned(),
                value,
            })
        } else if self.eat(Kind::Ident("print")) {
            Ok(Stmt::Print(self.parenthesized()?))
        } else {
            Err(self.error("expected `let` or `print`"))
        }
    }

    fn parenthesized(&mut self) -> Result<Expr, String> {
        self.expect(Kind::LParen, "expected `(`")?;
        let value = self.expression()?;
        self.expect(Kind::RParen, "expected `)`")?;
        Ok(value)
    }

    fn expression(&mut self) -> Result<Expr, String> {
        let mut lhs = self.product()?;
        while self.eat(Kind::Plus) {
            lhs = Expr::Add(Box::new(lhs), Box::new(self.product()?));
        }
        Ok(lhs)
    }

    fn product(&mut self) -> Result<Expr, String> {
        let mut lhs = self.atom()?;
        loop {
            if self.eat(Kind::Star) {
                lhs = Expr::Mul(Box::new(lhs), Box::new(self.atom()?));
            } else if self.eat(Kind::Slash) {
                lhs = Expr::Div(Box::new(lhs), Box::new(self.atom()?));
            } else {
                return Ok(lhs);
            }
        }
    }

    fn atom(&mut self) -> Result<Expr, String> {
        match self.current() {
            Kind::LParen => self.parenthesized(),
            Kind::Ident("input") if self.tokens[1].kind == Kind::LParen => {
                self.advance();
                self.advance();
                self.expect(Kind::RParen, "expected `)` after `input(`")?;
                Ok(Expr::Input)
            }
            Kind::Ident(name) => {
                if !self.bindings.contains(name) {
                    return Err(self.error(&format!("Undefined variable: {name}")));
                }
                self.advance();
                Ok(Expr::Var(name.to_owned()))
            }
            Kind::Minus | Kind::Integer(_) => {
                let negative = self.eat(Kind::Minus);
                let Kind::Integer(text) = self.current() else {
                    return Err(self.error("expected an integer after `-`"));
                };
                let n = integer(text, negative)
                    .map_err(|_| self.error("expected an i64 integer literal"))?;
                self.advance();
                Ok(Expr::Number(n))
            }
            _ => Err(self.error("expected an expression")),
        }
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
