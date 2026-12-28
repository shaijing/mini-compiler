use compiler_frontend::{Analysis, Span, analyze};
use lsp_types::{Position, Range, TextDocumentContentChangeEvent};
use tree_sitter::{InputEdit, Point};

pub struct Document {
    pub text: String,
    pub version: i32,
    pub analysis: Analysis,
    lines: Vec<usize>,
}

fn line_starts(text: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(text.match_indices('\n').map(|(i, _)| i + 1))
        .collect()
}

struct Index<'a> {
    text: &'a str,
    lines: &'a [usize],
}

impl Index<'_> {
    // LSP columns count UTF-16 units, Tree-sitter columns count UTF-8 bytes.
    pub fn offset(&self, position: Position) -> Option<usize> {
        let line = position.line as usize;
        let start = *self.lines.get(line)?;
        let end = self.lines.get(line + 1).copied().unwrap_or(self.text.len());
        let content = self.text[start..end].trim_end_matches(['\r', '\n']);
        let mut units = position.character as usize;
        for (i, c) in content.char_indices() {
            if units == 0 {
                return Some(start + i);
            }
            units = units.checked_sub(c.len_utf16())?;
        }
        Some(start + content.len())
    }

    fn point(&self, byte: usize) -> Point {
        let row = self.lines.partition_point(|&start| start <= byte) - 1;
        Point::new(row, byte - self.lines[row])
    }

    fn position(&self, byte: usize) -> Position {
        let row = self.point(byte).row;
        Position::new(
            row as u32,
            self.text[self.lines[row]..byte].encode_utf16().count() as u32,
        )
    }
}

impl Document {
    pub fn new(text: String, version: i32) -> Self {
        Self {
            analysis: analyze(&text, None),
            lines: line_starts(&text),
            text,
            version,
        }
    }

    fn index(&self) -> Index<'_> {
        Index {
            text: &self.text,
            lines: &self.lines,
        }
    }

    pub fn offset(&self, position: Position) -> Option<usize> {
        self.index().offset(position)
    }

    pub fn range(&self, span: Span) -> Range {
        Range::new(
            self.index().position(span.start),
            self.index().position(span.end),
        )
    }

    // A batch is sequential. Apply it to a copy so invalid edits cannot leave a
    // document with stale syntax or partially updated coordinates.
    pub fn change(
        &mut self,
        version: i32,
        changes: Vec<TextDocumentContentChangeEvent>,
    ) -> Option<()> {
        if version <= self.version {
            return None;
        }
        let mut tree = Some(self.analysis.tree.clone());
        let mut next = self.text.clone();
        let mut lines = self.lines.clone();
        for change in changes {
            if let Some(range) = change.range {
                let index = Index {
                    text: &next,
                    lines: &lines,
                };
                let start = index.offset(range.start)?;
                let end = index.offset(range.end)?;
                if start > end {
                    return None;
                }
                let start_position = index.point(start);
                let old_end_position = index.point(end);
                next.replace_range(start..end, &change.text);
                lines = line_starts(&next);
                if let Some(tree) = &mut tree {
                    let new_end_byte = start + change.text.len();
                    tree.edit(&InputEdit {
                        start_byte: start,
                        old_end_byte: end,
                        new_end_byte,
                        start_position,
                        old_end_position,
                        new_end_position: Index {
                            text: &next,
                            lines: &lines,
                        }
                        .point(new_end_byte),
                    });
                }
            } else {
                next = change.text;
                lines = line_starts(&next);
                tree = None;
            }
        }
        self.analysis = analyze(&next, tree.as_ref());
        self.text = next;
        self.lines = lines;
        self.version = version;
        Some(())
    }
}
