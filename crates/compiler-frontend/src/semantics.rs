use std::collections::HashMap;

use tree_sitter::Node;

use crate::{Diagnostic, DiagnosticKind, Span};

/// An identifier use and the declaration visible at that position, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reference {
    pub usage: Span,
    pub definition: Option<Span>,
}

pub(crate) fn resolve(
    source: &str,
    root: Node<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<Reference> {
    let mut bindings = HashMap::new();
    let mut references = Vec::new();
    let mut cursor = root.walk();
    for statement in root.named_children(&mut cursor) {
        if statement.has_error() || !matches!(statement.kind(), "let_statement" | "print_statement")
        {
            continue;
        }

        // In "let x = x + 1;" the initializer still sees the previous x.
        if let Some(value) = statement.child_by_field_name("value") {
            identifiers(value, &mut |node| {
                let name = &source[node.byte_range()];
                let usage = Span::from(node);
                let definition = bindings.get(name).copied();
                if definition.is_none() {
                    diagnostics.push(Diagnostic {
                        span: usage,
                        kind: DiagnosticKind::UndefinedVariable,
                        message: format!("Undefined variable: {name}"),
                    });
                }
                references.push(Reference { usage, definition });
            });
        }
        if let Some(name) = statement.child_by_field_name("name") {
            bindings.insert(&source[name.byte_range()], Span::from(name));
        }
    }
    references
}

fn identifiers(node: Node<'_>, visit: &mut impl FnMut(Node<'_>)) {
    if node.kind() == "identifier" {
        visit(node);
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        identifiers(child, visit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn analyze(source: &str) -> (Vec<Reference>, Vec<Diagnostic>) {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_mini::LANGUAGE.into())
            .unwrap();
        let tree = parser.parse(source, None).unwrap();
        let mut diagnostics = Vec::new();
        let references = resolve(source, tree.root_node(), &mut diagnostics);
        (references, diagnostics)
    }

    #[test]
    fn initializer_reads_previous_definition_in_byte_coordinates() {
        let source = "let 值 = 1; let 值 = (值 + 1); print(值);";
        let (references, diagnostics) = analyze(source);
        assert!(diagnostics.is_empty());
        let spans: Vec<_> = source
            .match_indices('值')
            .map(|(start, name)| Span {
                start,
                end: start + name.len(),
            })
            .collect();
        assert_eq!(
            references,
            [
                Reference {
                    usage: spans[2],
                    definition: Some(spans[0])
                },
                Reference {
                    usage: spans[3],
                    definition: Some(spans[1])
                },
            ]
        );
    }

    #[test]
    fn unresolved_uses_do_not_hide_later_references() {
        let (references, diagnostics) = analyze("let input = input + y; print(input + input());");
        assert_eq!(references.len(), 3);
        assert_eq!(diagnostics.len(), 2);
        for (reference, error) in references.iter().zip(&diagnostics) {
            assert_eq!(reference.definition, None);
            assert_eq!(reference.usage, error.span);
            assert_eq!(error.kind, DiagnosticKind::UndefinedVariable);
        }
        assert_eq!(references[2].definition, Some(Span { start: 4, end: 9 }));
    }
}
