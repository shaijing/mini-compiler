use compiler_core::{interpreter, lowering::Lowering};
use compiler_frontend::{DiagnosticKind, Span, analyze, parse};
use tree_sitter::{InputEdit, Node, Point};

#[test]
fn syntax_tree_preserves_tokens_and_comments() {
    fn leaves<'a>(node: Node<'_>, source: &'a str, tokens: &mut Vec<&'a str>) {
        if node.child_count() == 0 {
            tokens.push(&source[node.byte_range()]);
        } else {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                leaves(child, source, tokens);
            }
        }
    }

    let source = "let letter_2=-12i64; // comment\nprint(letter_2+3*4/2);";
    let analysis = analyze(source, None);
    assert!(analysis.diagnostics.is_empty());
    let root = analysis.tree.root_node();
    assert_eq!(root.end_byte(), source.len());
    let mut tokens = Vec::new();
    leaves(root, source, &mut tokens);
    assert_eq!(
        tokens,
        [
            "let",
            "letter_2",
            "=",
            "-",
            "12i64",
            ";",
            "// comment",
            "print",
            "(",
            "letter_2",
            "+",
            "3",
            "*",
            "4",
            "/",
            "2",
            ")",
            ";"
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
        ("/*", "1:1: unterminated"),
        ("print(🐛);", "1:7: unexpected character"),
        ("/* unfinished", "1:1: unterminated"),
        ("let x = x + 1;", "1:9: Undefined variable"),
        ("print(1)", "1:9: expected `;`"),
        ("print((1);", "1:10: expected `)`"),
        ("print(1 + );", "1:11: expected an expression"),
    ] {
        let error = parse(source).unwrap_err()[0].render(source);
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

#[test]
fn input_and_print_are_contextual_names() {
    let program = parse(
        "let input = 3;
         let print = input + input /* read */ ();
         let r#input = 7;
         print(print + r#input);
         print(input);",
    )
    .unwrap();
    let ir = Lowering::default().lower(&program).unwrap();
    assert_eq!(
        interpreter::execute_with_inputs(&ir, &[10]).unwrap(),
        [20, 3]
    );
}

#[test]
fn comments_between_tokens_do_not_change_operands() {
    let program = parse(
        "let/* one /* two */ end */_值2 = - /* sign */ 0b1_0i64;
         print(/* a */_值2 / /* b */ -1 + // continue
               0o7_i64);",
    )
    .unwrap();
    let ir = Lowering::default().lower(&program).unwrap();
    assert_eq!(interpreter::execute(&ir).unwrap(), [9]);
}

#[test]
fn rejects_invalid_names_and_incomplete_tokens() {
    for source in [
        "let let = 1;",
        "let _ = 1;",
        "let r#_ = 1;",
        "let r# = 1;",
        "let r#2 = 1;",
        "let 2a = 1;",
        "let x = 1; print(r#x);",
        "print(input(1));",
        "print(0x);",
        "print(0o8);",
        "print(0b_);",
        "print(1); /* outer /* inner */",
    ] {
        assert!(parse(source).is_err(), "{source}");
    }
}

#[test]
fn recovery_reports_errors_in_source_order_and_keeps_later_bindings() {
    let source = "print(1 + ); print(0b2); print(未定义); let x = 3; print(x);";
    let analysis = analyze(source, None);
    assert_eq!(parse(source).unwrap_err(), analysis.diagnostics);
    let errors: Vec<_> = analysis
        .diagnostics
        .iter()
        .map(|d| (d.kind, &source[d.span.start..d.span.end]))
        .collect();
    assert_eq!(
        errors,
        [
            (DiagnosticKind::Syntax, ""),
            (DiagnosticKind::InvalidInteger, "0b2"),
            (DiagnosticKind::UndefinedVariable, "未定义"),
        ]
    );
    assert_eq!(analysis.program.stmts.len(), 3);
    let x = source.find('x').unwrap();
    assert_eq!(
        analysis.references.last().unwrap().definition,
        Some(Span {
            start: x,
            end: x + 1
        })
    );
}

#[test]
fn incremental_edit_refreshes_name_resolution_and_byte_ranges() {
    let mut previous = analyze("let a = 42;\nprint(值);", None);
    assert_eq!(
        previous.diagnostics[0].kind,
        DiagnosticKind::UndefinedVariable
    );
    previous.tree.edit(&InputEdit {
        start_byte: 4,
        old_end_byte: 5,
        new_end_byte: 7,
        start_position: Point::new(0, 4),
        old_end_position: Point::new(0, 5),
        new_end_position: Point::new(0, 7),
    });
    let source = "let 值 = 42;\nprint(值);";
    let updated = analyze(source, Some(&previous.tree));
    assert!(updated.diagnostics.is_empty());
    assert_eq!(updated.references, analyze(source, None).references);
    assert_eq!(
        updated.references[0].definition,
        Some(Span { start: 4, end: 7 })
    );
    let ir = Lowering::default().lower(&updated.program).unwrap();
    assert_eq!(interpreter::execute(&ir).unwrap(), [42]);
}
