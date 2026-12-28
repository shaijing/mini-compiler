use std::iter::Peekable;
use std::str::CharIndices;

use crate::error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind<'a> {
    Let,
    Ident(&'a str),
    Integer(&'a str),
    Equal,
    Plus,
    Minus,
    Star,
    Slash,
    LParen,
    RParen,
    Semicolon,
    Eof,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token<'a> {
    pub kind: Kind<'a>,
    pub offset: usize,
}

fn eat(chars: &mut Peekable<CharIndices>, expected: char) -> bool {
    chars.next_if(|&(_, ch)| ch == expected).is_some()
}

/// Split source into tokens, keeping byte offsets and an explicit end marker.
pub fn tokenize(source: &str) -> Result<Vec<Token<'_>>, String> {
    let mut tokens = Vec::new();
    let mut chars = source.char_indices().peekable();
    while let Some((offset, ch)) = chars.next() {
        let kind = match ch {
            c if c.is_whitespace() => continue,
            '/' if eat(&mut chars, '/') => {
                chars.by_ref().find(|&(_, c)| c == '\n');
                continue;
            }
            '/' if eat(&mut chars, '*') => {
                let mut depth = 1;
                while depth > 0 {
                    match chars.next() {
                        Some((_, '/')) if eat(&mut chars, '*') => depth += 1,
                        Some((_, '*')) if eat(&mut chars, '/') => depth -= 1,
                        Some(_) => {}
                        None => return Err(error(source, offset, "unterminated block comment")),
                    }
                }
                continue;
            }
            '=' => Kind::Equal,
            '+' => Kind::Plus,
            '-' => Kind::Minus,
            '*' => Kind::Star,
            '/' => Kind::Slash,
            '(' => Kind::LParen,
            ')' => Kind::RParen,
            ';' => Kind::Semicolon,
            c if c.is_alphabetic() || c.is_ascii_digit() || c == '_' => {
                // Keep Rust-style raw identifiers (e.g. r#let) as one name.
                if ch == 'r'
                    && eat(&mut chars, '#')
                    && !chars
                        .peek()
                        .is_some_and(|&(_, c)| c.is_alphabetic() || c == '_')
                {
                    return Err(error(source, offset, "expected a name after `r#`"));
                }
                while chars
                    .next_if(|&(_, c)| c.is_alphanumeric() || c == '_')
                    .is_some()
                {}
                let end = chars.peek().map_or(source.len(), |&(i, _)| i);
                match &source[offset..end] {
                    "let" => Kind::Let,
                    "_" | "r#_" => return Err(error(source, offset, "expected an identifier")),
                    text if ch.is_ascii_digit() => Kind::Integer(text),
                    text => Kind::Ident(text),
                }
            }
            _ => {
                return Err(error(
                    source,
                    offset,
                    &format!("unexpected character `{ch}`"),
                ));
            }
        };
        tokens.push(Token { kind, offset });
    }
    tokens.push(Token {
        kind: Kind::Eof,
        offset: source.len(),
    });
    Ok(tokens)
}
