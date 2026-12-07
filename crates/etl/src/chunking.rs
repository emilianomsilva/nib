use crate::tree::{Block, DocumentTree, Table};
use crate::{ChunkKind, EtlError, ExtractedChunk, LimitKind};

pub const DEFAULT_MAX_CHUNK_CHARS: usize = 2048;
pub const MIN_CHUNK_CHARS: usize = 400;

pub fn chunk_document(tree: &DocumentTree) -> Vec<ExtractedChunk> {
    chunk_document_with_max(tree, DEFAULT_MAX_CHUNK_CHARS)
}

pub fn chunk_document_with_max(tree: &DocumentTree, max_chunk_chars: usize) -> Vec<ExtractedChunk> {
    let mut out = Vec::new();
    let mut pending: Option<(String, ChunkKind, String)> = None;
    for section in &tree.sections {
        chunk_section(section, &[], &mut out, &mut pending, max_chunk_chars);
    }
    flush_pending(&mut out, &mut pending);
    out
}

/// Structured chunking with bounded overlap and a hard maximum chunk count.
/// Overlap is added only when the destination chunk has spare capacity, so the
/// configured max_chunk_chars remains a strict upper bound.
pub fn chunk_document_with_limits(
    tree: &DocumentTree,
    max_chunk_chars: usize,
    overlap_chars: usize,
    max_chunks: usize,
) -> Result<Vec<ExtractedChunk>, EtlError> {
    let mut chunks = chunk_document_with_max(tree, max_chunk_chars);
    if chunks.len() > max_chunks {
        return Err(EtlError::InputLimit {
            limit: LimitKind::MaxChunks,
            actual: chunks.len() as u64,
        });
    }
    if overlap_chars == 0 || chunks.len() < 2 {
        return Ok(chunks);
    }
    for i in 1..chunks.len() {
        if chunks[i - 1].section != chunks[i].section {
            continue;
        }
        if !matches!(chunks[i].kind, ChunkKind::Paragraph | ChunkKind::ListItem) {
            continue;
        }
        let current_len = chunks[i].text.chars().count();
        if current_len >= max_chunk_chars {
            continue;
        }
        let room = max_chunk_chars - current_len;
        let take = overlap_chars.min(room);
        if take == 0 {
            continue;
        }
        let previous: Vec<char> = chunks[i - 1].text.chars().collect();
        let start = previous.len().saturating_sub(take);
        let prefix: String = previous[start..].iter().collect();
        if !prefix.trim().is_empty() {
            chunks[i].text = format!(
                "{}{}{}",
                prefix,
                if prefix.chars().last().is_some_and(char::is_whitespace) {
                    ""
                } else {
                    " "
                },
                chunks[i].text,
            );
        }
    }
    Ok(chunks)
}

fn chunk_section(
    section: &crate::tree::Section,
    ancestors: &[&crate::tree::Section],
    out: &mut Vec<ExtractedChunk>,
    pending: &mut Option<(String, ChunkKind, String)>,
    max_chunk_chars: usize,
) {
    let path = section.heading_path(ancestors);
    let next_ancestors: Vec<&crate::tree::Section> = ancestors
        .iter()
        .copied()
        .chain(std::iter::once(section))
        .collect();

    for block in &section.blocks {
        match block {
            Block::Paragraph(text) => {
                emit_text_chunks(
                    &path,
                    ChunkKind::Paragraph,
                    text,
                    out,
                    pending,
                    max_chunk_chars,
                );
            }
            Block::List(items) => {
                let joined = items
                    .iter()
                    .enumerate()
                    .map(|(i, s)| format!("{}. {s}", i + 1))
                    .collect::<Vec<_>>()
                    .join("\n");
                emit_text_chunks(
                    &path,
                    ChunkKind::ListItem,
                    &joined,
                    out,
                    pending,
                    max_chunk_chars,
                );
            }
            Block::Table(t) => {
                emit_table_chunks(&path, t, out, pending);
            }
            Block::TocEntry(e) => {
                let text = format!(
                    "ToC: {}{}",
                    e.title,
                    e.page_number
                        .map(|p| format!(" (p.{p})"))
                        .unwrap_or_default()
                );
                emit_text_chunks(
                    &path,
                    ChunkKind::TocEntry,
                    &text,
                    out,
                    pending,
                    max_chunk_chars,
                );
            }
        }
    }
    for child in &section.children {
        chunk_section(child, &next_ancestors, out, pending, max_chunk_chars);
    }
    flush_pending(out, pending);
}

fn emit_text_chunks(
    path: &str,
    kind: ChunkKind,
    text: &str,
    out: &mut Vec<ExtractedChunk>,
    pending: &mut Option<(String, ChunkKind, String)>,
    max_chunk_chars: usize,
) {
    if text.trim().is_empty() {
        return;
    }
    let trimmed = text.trim();
    if trimmed.chars().count() <= max_chunk_chars {
        append_to_pending(path, kind, trimmed, out, pending, max_chunk_chars);
        return;
    }
    let paragraphs: Vec<&str> = trimmed.split("\n\n").collect();
    for para in paragraphs {
        if para.chars().count() <= max_chunk_chars {
            append_to_pending(path, kind, para, out, pending, max_chunk_chars);
        } else {
            let mut start = 0;
            let chars: Vec<char> = para.chars().collect();
            while start < chars.len() {
                let mut end = (start + max_chunk_chars).min(chars.len());
                if end < chars.len() {
                    for i in (start..end).rev() {
                        if (chars[i] == '.' || chars[i] == '?' || chars[i] == '!')
                            && i + 1 < chars.len()
                            && chars[i + 1].is_whitespace()
                        {
                            end = i + 1;
                            break;
                        }
                    }
                }
                let piece: String = chars[start..end].iter().collect();
                append_to_pending(path, kind, piece.trim(), out, pending, max_chunk_chars);
                start = end;
                while start < chars.len() && chars[start].is_whitespace() {
                    start += 1;
                }
            }
        }
    }
}

fn emit_table_chunks(
    path: &str,
    table: &Table,
    out: &mut Vec<ExtractedChunk>,
    pending: &mut Option<(String, ChunkKind, String)>,
) {
    flush_pending(out, pending);
    if table.rows.is_empty() {
        return;
    }
    let header_row = table.rows[0].clone();
    let header_text = header_row.join(" | ");
    for (i, row) in table.rows.iter().enumerate() {
        if i == 0 {
            out.push(ExtractedChunk {
                ordinal: out.len() as u64,
                text: format!("[Table header] {header_text}"),
                section: path.split(" / ").map(|s| s.to_string()).collect(),
                kind: ChunkKind::TableRow,
            });
            continue;
        }
        let row_text = row.join(" | ");
        let full = format!("[Table: {header_text}] {row_text}");
        out.push(ExtractedChunk {
            ordinal: out.len() as u64,
            text: full,
            section: path.split(" / ").map(|s| s.to_string()).collect(),
            kind: ChunkKind::TableRow,
        });
    }
}

fn append_to_pending(
    path: &str,
    kind: ChunkKind,
    text: &str,
    out: &mut Vec<ExtractedChunk>,
    pending: &mut Option<(String, ChunkKind, String)>,
    max_chunk_chars: usize,
) {
    if let Some((p_path, p_kind, p_text)) = pending.take() {
        if p_path == path
            && p_kind == kind
            && p_text.chars().count() + text.chars().count() + 2 <= max_chunk_chars
        {
            let merged = format!("{p_text}\n\n{text}");
            *pending = Some((p_path, p_kind, merged));
            return;
        }
        out.push(ExtractedChunk {
            ordinal: out.len() as u64,
            text: p_text,
            section: p_path.split(" / ").map(|s| s.to_string()).collect(),
            kind: p_kind,
        });
    }
    if text.chars().count() < MIN_CHUNK_CHARS {
        *pending = Some((path.to_string(), kind, text.to_string()));
    } else {
        out.push(ExtractedChunk {
            ordinal: out.len() as u64,
            text: text.to_string(),
            section: path.split(" / ").map(|s| s.to_string()).collect(),
            kind,
        });
    }
}

fn flush_pending(out: &mut Vec<ExtractedChunk>, pending: &mut Option<(String, ChunkKind, String)>) {
    if let Some((path, kind, text)) = pending.take() {
        if !text.trim().is_empty() {
            out.push(ExtractedChunk {
                ordinal: out.len() as u64,
                text,
                section: path.split(" / ").map(|s| s.to_string()).collect(),
                kind,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::{Block, DocumentTree, Section, Table};

    #[test]
    fn empty_tree_no_chunks() {
        let tree = DocumentTree::default();
        let chunks = chunk_document(&tree);
        assert!(chunks.is_empty());
    }

    #[test]
    fn single_section_short_content_one_chunk() {
        let mut sec = Section::new(Some("1".to_string()), "Intro".to_string(), 1, 1);
        sec.blocks
            .push(Block::Paragraph("Hello world.".to_string()));
        let tree = DocumentTree {
            sections: vec![sec],
        };
        let chunks = chunk_document(&tree);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].kind, ChunkKind::Paragraph);
        assert!(chunks[0].section.iter().any(|s| s.contains("Intro")));
    }

    #[test]
    fn table_with_header_and_rows_emits_per_row_chunks() {
        let mut sec = Section::new(Some("2".to_string()), "Results".to_string(), 1, 2);
        sec.blocks.push(Block::Table(Table {
            rows: vec![
                vec!["A".to_string(), "B".to_string()],
                vec!["1".to_string(), "2".to_string()],
                vec!["3".to_string(), "4".to_string()],
            ],
            caption: None,
        }));
        let tree = DocumentTree {
            sections: vec![sec],
        };
        let chunks = chunk_document(&tree);
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].kind, ChunkKind::TableRow);
        assert!(chunks[0].text.contains("[Table header]"));
        assert!(chunks[1].text.contains("[Table: A | B] 1 | 2"));
    }

    #[test]
    fn long_paragraph_splits_at_sentence_boundaries() {
        let mut sec = Section::new(None, "Body".to_string(), 1, 1);
        let mut text = String::new();
        for i in 0..500 {
            text.push_str(&format!("Sentence number {i}. "));
        }
        sec.blocks.push(Block::Paragraph(text));
        let tree = DocumentTree {
            sections: vec![sec],
        };
        let chunks = chunk_document(&tree);
        assert!(chunks.len() > 1);
        for ch in &chunks {
            assert!(
                ch.text.chars().count() <= DEFAULT_MAX_CHUNK_CHARS + 50,
                "chunk len {} exceeds cap",
                ch.text.chars().count()
            );
        }
    }
}
