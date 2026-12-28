use tree_sitter::Node;

/// Half-open UTF-8 byte range in the source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl From<Node<'_>> for Span {
    fn from(node: Node<'_>) -> Self {
        Self {
            start: node.start_byte(),
            end: node.end_byte(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticKind {
    Syntax,
    InvalidInteger,
    UndefinedVariable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub kind: DiagnosticKind,
    pub span: Span,
    pub message: String,
}

impl Diagnostic {
    pub(crate) fn invalid(node: Node<'_>, message: impl Into<String>) -> Self {
        Self {
            kind: DiagnosticKind::InvalidInteger,
            span: node.into(),
            message: message.into(),
        }
    }

    /// Format for the CLI using one-based lines and Unicode scalar columns.
    pub fn render(&self, source: &str) -> String {
        let before = &source[..self.span.start];
        let line = before.bytes().filter(|&b| b == b'\n').count() + 1;
        let column = before.rsplit('\n').next().unwrap().chars().count() + 1;
        format!("{line}:{column}: {}", self.message)
    }
}

pub(crate) fn collect(source: &str, node: Node<'_>, diagnostics: &mut Vec<Diagnostic>) {
    if !node.has_error() {
        return;
    }
    let mut span = Span::from(node);
    let message = if node.kind() == "unterminated_block_comment" {
        "unterminated block comment".into()
    } else if node.is_missing() {
        // Missing nodes are anchored immediately after the previous token.
        span.start = source.len() - source[span.start..].trim_start().len();
        span.end = span.start;
        match node.kind() {
            "identifier" if node.next_sibling().is_some_and(|n| n.kind() == "=") => {
                "expected a variable name".into()
            }
            "identifier" => "expected an expression".into(),
            "integer" => "expected an integer".into(),
            kind => format!("expected `{kind}`"),
        }
    } else if node.is_error() {
        let (location, message) = recovery_error(source, node);
        span = location;
        message
    } else {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            collect(source, child, diagnostics);
        }
        return;
    };
    diagnostics.push(Diagnostic {
        kind: DiagnosticKind::Syntax,
        span,
        message,
    });
}

// Recovery can wrap an invalid token or an unmatched '(' in a larger ERROR.
fn recovery_error(source: &str, node: Node<'_>) -> (Span, String) {
    let mut cursor = node.walk();
    let mut depth = 0;
    for child in node.children(&mut cursor) {
        match child.kind() {
            "unclosed_comment" | "unterminated_block_comment" => {
                return (child.into(), "unterminated block comment".into());
            }
            "ERROR" if child.child_count() == 0 => {
                let text = &source[child.byte_range()];
                return (child.into(), format!("unexpected character `{text}`"));
            }
            "(" => depth += 1,
            ")" => depth -= 1,
            ";" if depth > 0 => {
                let start = child.start_byte();
                return (Span { start, end: start }, "expected `)`".into());
            }
            _ => {}
        }
    }
    (node.into(), "unexpected syntax".into())
}
