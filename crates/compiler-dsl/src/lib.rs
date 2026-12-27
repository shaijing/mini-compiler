use std::collections::HashSet;

use compiler_core::ast::{Expr, Program, Stmt};
use compiler_core::ir::IR;
use compiler_core::lowering::Lowering;
use compiler_core::passes::{Pass, constant_folding::ConstantFolding, dce::DeadCodeElimination};
use compiler_core::verifier;
use syn::parse::{Parse, ParseStream};
use syn::{Error, Ident, LitInt, Result, Token, parenthesized};

mod keyword {
    syn::custom_keyword!(print);
}

pub struct Input {
    pub program: Program,
}

impl Input {
    /// Lower and optimize the DSL for both the macro and the native compiler.
    pub fn into_ir(self) -> std::result::Result<IR, String> {
        let mut ir = Lowering::default().lower(&self.program)?;
        verifier::verify(&ir)?;
        ConstantFolding.run(&mut ir)?;
        verifier::verify(&ir)?;
        DeadCodeElimination.run(&mut ir)?;
        verifier::verify(&ir)?;
        Ok(ir)
    }
}

impl Parse for Input {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let mut stmts = Vec::new();
        let mut bindings = HashSet::new();
        while !input.is_empty() {
            let lookahead = input.lookahead1();
            let stmt = if lookahead.peek(Token![let]) {
                input.parse::<Token![let]>()?;
                let name = input.parse::<Ident>()?.to_string();
                input.parse::<Token![=]>()?;
                let value = expression(input, &bindings)?;
                bindings.insert(name.clone());
                Stmt::Let { name, value }
            } else if lookahead.peek(keyword::print) {
                input.parse::<keyword::print>()?;
                let contents;
                parenthesized!(contents in input);
                let value = expression(&contents, &bindings)?;
                if !contents.is_empty() {
                    return Err(contents.error("expected the end of the print expression"));
                }
                Stmt::Print(value)
            } else {
                return Err(lookahead.error());
            };
            input.parse::<Token![;]>()?;
            stmts.push(stmt);
        }
        Ok(Self {
            program: Program { stmts },
        })
    }
}

fn expression(input: ParseStream<'_>, bindings: &HashSet<String>) -> Result<Expr> {
    let mut lhs = product(input, bindings)?;
    while input.peek(Token![+]) {
        input.parse::<Token![+]>()?;
        let rhs = product(input, bindings)?;
        lhs = Expr::Add(Box::new(lhs), Box::new(rhs));
    }
    Ok(lhs)
}

fn product(input: ParseStream<'_>, bindings: &HashSet<String>) -> Result<Expr> {
    let mut lhs = atom(input, bindings)?;
    while input.peek(Token![*]) {
        input.parse::<Token![*]>()?;
        let rhs = atom(input, bindings)?;
        lhs = Expr::Mul(Box::new(lhs), Box::new(rhs));
    }
    Ok(lhs)
}

fn atom(input: ParseStream<'_>, bindings: &HashSet<String>) -> Result<Expr> {
    let lookahead = input.lookahead1();
    if lookahead.peek(syn::token::Paren) {
        let contents;
        parenthesized!(contents in input);
        let value = expression(&contents, bindings)?;
        if !contents.is_empty() {
            return Err(contents.error("expected the end of the parenthesized expression"));
        }
        Ok(value)
    } else if lookahead.peek(LitInt) || lookahead.peek(Token![-]) {
        let minus = input.parse::<Option<Token![-]>>()?;
        let literal = input.parse::<LitInt>()?;
        if !matches!(literal.suffix(), "" | "i64") {
            return Err(Error::new(
                literal.span(),
                "expected an i64 integer literal",
            ));
        }
        let digits = literal.base10_digits();
        let signed = match minus {
            Some(_) => format!("-{digits}"),
            None => digits.to_owned(),
        };
        signed
            .parse()
            .map(Expr::Number)
            .map_err(|error| Error::new(literal.span(), error))
    } else if lookahead.peek(Ident) {
        let ident = input.parse::<Ident>()?;
        let name = ident.to_string();
        if !bindings.contains(&name) {
            return Err(Error::new(
                ident.span(),
                format!("Undefined variable: {name}"),
            ));
        }
        Ok(Expr::Var(name))
    } else {
        Err(lookahead.error())
    }
}
