use compiler_core::{interpreter, lowering::Lowering};
use compiler_frontend::lexer::{Kind::*, tokenize};
use compiler_frontend::parse;

#[test]
fn lexer_separates_words_literals_and_punctuation() {
    let source = "let letter_2=-12i64; // comment\nprint(letter_2+3*4/2);";
    let tokens = tokenize(source).unwrap();
    assert_eq!(tokens.last().unwrap().offset, source.len());
    let kinds: Vec<_> = tokens.iter().map(|t| t.kind).collect();
    assert_eq!(
        kinds,
        [
            Let,
            Ident("letter_2"),
            Equal,
            Minus,
            Integer("12i64"),
            Semicolon,
            Ident("print"),
            LParen,
            Ident("letter_2"),
            Plus,
            Integer("3"),
            Star,
            Integer("4"),
            Slash,
            Integer("2"),
            RParen,
            Semicolon,
            Eof,
        ]
    );
}

#[test]
fn precedence_grouping_and_shadowing() {
    let program = parse(
        "let x = 2 + 3 * 4;
         print(x);
         let x = (x + 1) * -2;
         print(x);
         print((2 + 3) * 4);",
    )
    .unwrap();
    let ir = Lowering::default().lower(&program).unwrap();
    assert_eq!(interpreter::execute(&ir).unwrap(), [14, -30, 20]);
}

#[test]
fn comments_identifiers_and_integer_spellings() {
    assert!(
        parse("/* outer /* inner */ */ // end")
            .unwrap()
            .stmts
            .is_empty()
    );
    let program = parse(
        "let 值 = 1_000i64 + 0xff + 0o10 + 0b11;
         let r#let = -0x8000_0000_0000_0000;
         print(值);
         print(r#let);",
    )
    .unwrap();
    let ir = Lowering::default().lower(&program).unwrap();
    assert_eq!(interpreter::execute(&ir).unwrap(), [1266, i64::MIN]);
}

#[test]
fn diagnostics_point_to_characters_and_end_of_input() {
    for (source, prefix) in [
        ("let 值 = 1;\nprint(值 % 2);", "2:9: unexpected character"),
        ("print(1 / );", "1:11: expected an expression"),
        ("/* unfinished", "1:1: unterminated"),
        ("let x = x + 1;", "1:9: Undefined variable"),
        ("print(1)", "1:9: expected `;`"),
        ("print((1);", "1:10: expected `)`"),
        ("print(1 + );", "1:11: expected an expression"),
    ] {
        let error = parse(source).unwrap_err();
        assert!(error.starts_with(prefix), "{source}: {error}");
    }
}

#[test]
fn division_is_left_associative_and_truncates_toward_zero() {
    let program = parse(
        "let n = 23;
         print(2 + n / 5 * 3);
         print(n / 5 / 2);
         print(n / (5 / 2));
         print(-7 / 2);
         print(7 / -2);
         print(-7 /* numerator */ / /* denominator */ -2);
         print(-9223372036854775808 / -1);",
    )
    .unwrap();
    let raw = Lowering::default().lower(&program).unwrap();
    let folded = compiler_core::optimized_ir(&program).unwrap();
    assert!(raw.to_string().contains("div %0,"));
    assert!(!folded.to_string().contains("div "));
    for ir in [raw, folded] {
        assert_eq!(
            interpreter::execute(&ir).unwrap(),
            [14, 2, 11, -3, -3, 3, i64::MIN]
        );
    }
}

#[test]
fn unused_division_by_zero_is_still_an_error() {
    use compiler_core::passes::{Pass, dce::DeadCodeElimination};

    let program = parse("let zero = 1 / 2; let unused = 42 / zero;").unwrap();
    let mut ir = Lowering::default().lower(&program).unwrap();
    assert_eq!(interpreter::execute(&ir).unwrap_err(), "division by zero");
    assert_eq!(
        compiler_core::optimized_ir(&program).unwrap_err(),
        "division by zero"
    );
    DeadCodeElimination.run(&mut ir).unwrap();
    assert_eq!(interpreter::execute(&ir).unwrap_err(), "division by zero");
}

#[test]
fn rejects_invalid_literals_and_unsupported_syntax() {
    for source in [
        "print(9223372036854775808);",
        "print(-9223372036854775809);",
        "print(1u64);",
        "print(0b2);",
        "print(1 - 2);",
        "let x = 1; print(-x);",
        "print();",
        "print(1); 2",
    ] {
        assert!(parse(source).is_err(), "{source}");
    }
}
