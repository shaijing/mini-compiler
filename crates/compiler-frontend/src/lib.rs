//! Text frontend for .mini files. Both the lexer and parser borrow the source.

pub mod lexer;
mod parser;

pub use parser::parse;

// Only compute line and column when reporting an error. Token offsets are bytes.
fn error(source: &str, offset: usize, message: &str) -> String {
    let before = &source[..offset];
    let line = before.bytes().filter(|&b| b == b'\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap().chars().count() + 1;
    format!("{line}:{column}: {message}")
}
