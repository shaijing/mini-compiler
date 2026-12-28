//! Tree-sitter frontend for .mini source files.

mod diagnostic;
mod semantics;
mod syntax;

use compiler_core::ast::Program;
pub use diagnostic::{Diagnostic, DiagnosticKind, Span};
pub use semantics::Reference;
use tree_sitter::{Parser, Tree};

/// Partial results for editor features. Only complete statements enter the AST.
#[derive(Debug)]
pub struct Analysis {
    pub tree: Tree,
    pub program: Program,
    pub references: Vec<Reference>,
    pub diagnostics: Vec<Diagnostic>,
}

/// For incremental parsing, first apply the source edits to the previous tree
/// with Tree::edit. Name resolution runs again over the resulting tree.
pub fn analyze(source: &str, old_tree: Option<&Tree>) -> Analysis {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_mini::LANGUAGE.into())
        .expect("incompatible Mini grammar");
    let tree = parser
        .parse(source, old_tree)
        .expect("Mini parser configured without cancellation");
    let root = tree.root_node();
    let mut diagnostics = Vec::new();
    diagnostic::collect(source, root, &mut diagnostics);
    let program = syntax::lower(source, root, &mut diagnostics);
    let references = semantics::resolve(source, root, &mut diagnostics);
    diagnostics.sort_by_key(|diagnostic| diagnostic.span.start);
    Analysis {
        tree,
        program,
        references,
        diagnostics,
    }
}

/// Strict compiler entry point. Never compile partial results.
pub fn parse(source: &str) -> Result<Program, Vec<Diagnostic>> {
    let analysis = analyze(source, None);
    if analysis.diagnostics.is_empty() {
        Ok(analysis.program)
    } else {
        Err(analysis.diagnostics)
    }
}
