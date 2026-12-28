use std::collections::BTreeSet;

use compiler_frontend::{Span, analyze};
use lsp_types::{CompletionItemKind, Location, TextEdit, Uri};
use serde_json::{Value, json};

use crate::document::Document;

impl Document {
    // Name span and the byte at which the binding enters scope.
    fn declarations(&self) -> Vec<(Span, usize)> {
        let root = self.analysis.tree.root_node();
        let mut cursor = root.walk();
        root.named_children(&mut cursor)
            .filter(|n| n.kind() == "let_statement" && !n.has_error())
            .filter_map(|n| Some((n.child_by_field_name("name")?.into(), n.end_byte())))
            .collect()
    }

    fn name(&self, span: Span) -> &str {
        &self.text[span.start..span.end]
    }

    // Include the caret immediately after a name, as when triggering rename
    // after typing the last character.
    pub fn symbol(&self, byte: usize) -> Option<(Span, Span)> {
        let at = |s: Span| (s.start..=s.end).contains(&byte);
        if let Some(r) = self.analysis.references.iter().find(|r| at(r.usage)) {
            return Some((r.usage, r.definition?));
        }
        let (name, _) = self
            .declarations()
            .into_iter()
            .find(|&(name, _)| at(name))?;
        Some((name, name))
    }

    pub fn occurrences(&self, definition: Span, include: bool) -> impl Iterator<Item = Span> + '_ {
        include.then_some(definition).into_iter().chain(
            self.analysis
                .references
                .iter()
                .filter(move |r| r.definition == Some(definition))
                .map(|r| r.usage),
        )
    }

    pub fn location(&self, uri: &Uri, span: Span) -> Location {
        Location::new(uri.clone(), self.range(span))
    }

    pub fn hover(&self, byte: usize) -> Value {
        if let Some((usage, def)) = self.symbol(byte) {
            return json!({"contents":format!("let {}: i64 (line {})",self.name(def),self.range(def).start.line+1),
                "range":self.range(usage)});
        }
        let root = self.analysis.tree.root_node();
        let Some(node) = root.descendant_for_byte_range(byte, byte) else {
            return Value::Null;
        };
        let text = match node.kind() {
            "input" => "input() → i64",
            "print" => "print(value: i64)",
            "integer" => "i64",
            _ => return Value::Null,
        };
        json!({"contents":text,"range":self.range(node.into())})
    }

    pub fn completions(&self, byte: usize) -> Value {
        let root = self.analysis.tree.root_node();
        if root
            .descendant_for_byte_range(byte, byte)
            .is_some_and(|n| n.kind().ends_with("comment"))
        {
            return json!([]);
        }
        let mut items = vec![
            json!({"label":"let", "kind":CompletionItemKind::KEYWORD}),
            json!({"label":"print", "detail":"print(i64)", "kind":CompletionItemKind::FUNCTION}),
            json!({"label":"input", "detail":"input() → i64", "kind":CompletionItemKind::FUNCTION}),
        ];
        let names: BTreeSet<_> = self
            .declarations()
            .into_iter()
            .filter(|&(_, end)| end <= byte)
            .map(|(name, _)| self.name(name))
            .collect();
        items.extend(
            names.into_iter().map(
                |name| json!({"label":name,"kind":CompletionItemKind::VARIABLE,"detail":"i64"}),
            ),
        );
        Value::Array(items)
    }

    pub fn rename(&self, uri: &Uri, def: Span, name: &str) -> Result<Value, String> {
        if !self.analysis.diagnostics.is_empty() {
            return Err("Fix document errors before renaming".into());
        }
        // Validate the entire replacement as one Mini identifier, including
        // raw identifiers and contextual keywords. Never insert extra tokens.
        let probe = analyze(&format!("let {name} = 0;"), None);
        let candidate = probe
            .tree
            .root_node()
            .named_child(0)
            .and_then(|n| n.child_by_field_name("name"));
        if !probe.diagnostics.is_empty()
            || candidate.is_none_or(|n| n.byte_range() != (4..4 + name.len()))
        {
            return Err("Expected a Mini identifier".into());
        }
        if self.name(def) != name
            && self
                .declarations()
                .iter()
                .any(|&(s, _)| self.name(s) == name)
        {
            return Err(format!("The name {name} is already bound in this file"));
        }
        let edits: Vec<_> = self
            .occurrences(def, true)
            .map(|s| TextEdit::new(self.range(s), name.into()))
            .collect();
        Ok(json!({"changes":{(uri.as_str()): edits}}))
    }
}
