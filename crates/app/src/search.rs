use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::library::Pagination;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SearchScope {
    Items,
    Chunks,
    #[default]
    Both,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchFilter {
    pub collection_id: Option<i64>,
    pub tag: Option<String>,
    pub document_type: Option<String>,
    pub starred: Option<bool>,
    pub author: Option<String>,
    pub year_min: Option<i64>,
    pub year_max: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SearchQuery {
    pub query: String,
    pub scope: SearchScope,
    pub filter: SearchFilter,
    pub page: Pagination,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HighlightSpan {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnippetResult {
    pub text: String,
    pub spans: Vec<HighlightSpan>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SearchScoreComponents {
    pub bm25: f64,
    pub identifier: f64,
    pub title: f64,
    pub authors: f64,
    pub year: f64,
    pub fulltext: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchMatchResult {
    pub item_id: i64,
    pub chunk_id: Option<i64>,
    pub entity_kind: String,
    pub title: String,
    pub section: Option<String>,
    pub matched_field: String,
    pub snippet: Option<SnippetResult>,
    pub score: f64,
    pub score_components: SearchScoreComponents,
    pub page_start: Option<i64>,
    pub page_end: Option<i64>,
    pub source_locator: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageInfo {
    pub limit: usize,
    pub offset: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub matches: Vec<SearchMatchResult>,
    pub total: usize,
    pub limit: usize,
    pub offset: usize,
    pub page: PageInfo,
    pub has_more: bool,
    pub candidate_limited: bool,
}

pub fn validate_fts_query(query: &str) -> Result<(), AppError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidInput("empty search query".to_string()));
    }
    if !trimmed.matches('"').count().is_multiple_of(2) {
        return Err(AppError::InvalidInput(
            "unbalanced quotes in search query".to_string(),
        ));
    }
    Ok(())
}

pub fn parse_fts5_snippet(raw: &str) -> Option<SnippetResult> {
    if raw.is_empty() {
        return None;
    }
    let mut text = String::new();
    let mut spans = Vec::new();
    let mut in_match = false;
    let mut match_start = 0;

    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if i + 2 < chars.len() && chars[i] == '<' && chars[i + 1] == 'b' && chars[i + 2] == '>' {
            in_match = true;
            match_start = text.len();
            i += 3;
        } else if i + 3 < chars.len()
            && chars[i] == '<'
            && chars[i + 1] == '/'
            && chars[i + 2] == 'b'
            && chars[i + 3] == '>'
        {
            if in_match {
                spans.push(HighlightSpan {
                    start: match_start,
                    end: text.len(),
                });
                in_match = false;
            }
            i += 4;
        } else if chars[i] == '[' {
            in_match = true;
            match_start = text.len();
            i += 1;
        } else if chars[i] == ']' {
            if in_match {
                spans.push(HighlightSpan {
                    start: match_start,
                    end: text.len(),
                });
                in_match = false;
            }
            i += 1;
        } else {
            text.push(chars[i]);
            i += 1;
        }
    }

    Some(SnippetResult { text, spans })
}

pub fn search(
    conn: &Connection,
    req: SearchQuery,
    candidate_limit: usize,
) -> Result<SearchResult, AppError> {
    validate_fts_query(&req.query)?;

    let (limit, offset) = req.page.normalize();
    let cap = candidate_limit.clamp(50, 1000).max(offset + limit);

    let doc_type = req
        .filter
        .document_type
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty());
    let starred = req.filter.starred.map(|s| if s { 1i64 } else { 0i64 });
    let author = req
        .filter
        .author
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty());
    let tag = req
        .filter
        .tag
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty());

    let mut matches = Vec::new();

    if req.scope == SearchScope::Items || req.scope == SearchScope::Both {
        let items_sql = r#"
            SELECT li.id, li.title,
                   snippet(items_fts, 2, '<b>', '</b>', '...', 20),
                   bm25(items_fts) as rank
            FROM items_fts
            JOIN library_items li ON li.id = items_fts.rowid
            WHERE items_fts MATCH ?1
              AND li.trashed_at IS NULL
              AND (?2 IS NULL OR LOWER(li.document_type) = LOWER(?2))
              AND (?3 IS NULL OR li.starred = ?3)
              AND (?4 IS NULL OR li.year >= ?4)
              AND (?5 IS NULL OR li.year <= ?5)
              AND (?6 IS NULL OR LOWER(COALESCE(li.authors_json, '')) LIKE '%' || LOWER(?6) || '%')
              AND (?7 IS NULL OR EXISTS (
                  SELECT 1 FROM item_tags it
                  JOIN tags t ON t.id = it.tag_id
                  WHERE it.item_id = li.id AND LOWER(t.name) = LOWER(?7)
              ))
              AND (?8 IS NULL OR EXISTS (
                  SELECT 1 FROM item_collections ic
                  WHERE ic.item_id = li.id AND ic.collection_id = ?8
              ))
            ORDER BY rank ASC
            LIMIT ?9
        "#;

        let mut stmt = conn.prepare(items_sql)?;
        let rows = stmt.query_map(
            rusqlite::params![
                &req.query,
                doc_type,
                starred,
                req.filter.year_min,
                req.filter.year_max,
                author,
                tag,
                req.filter.collection_id,
                cap as i64,
            ],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, f64>(3)?,
                ))
            },
        )?;

        for row in rows {
            let (item_id, title, raw_snippet, rank) = row?;
            let snippet = raw_snippet.as_deref().and_then(parse_fts5_snippet);
            let bm25_score = rank.abs();

            matches.push(SearchMatchResult {
                item_id,
                chunk_id: None,
                entity_kind: "item".to_string(),
                title,
                section: None,
                matched_field: "metadata".to_string(),
                snippet,
                score: bm25_score,
                score_components: SearchScoreComponents {
                    bm25: bm25_score,
                    ..Default::default()
                },
                page_start: None,
                page_end: None,
                source_locator: None,
            });
        }
    }

    if req.scope == SearchScope::Chunks || req.scope == SearchScope::Both {
        let chunks_sql = r#"
            SELECT c.id, c.section,
                   snippet(chunks_fts, 0, '<b>', '</b>', '...', 25),
                   bm25(chunks_fts) as rank,
                   li.id as item_id,
                   li.title as item_title
            FROM chunks_fts
            JOIN chunks c ON c.id = chunks_fts.rowid
            JOIN revisions r ON r.id = c.revision_id AND r.active = 1
            JOIN documents d ON d.id = r.document_id
            JOIN library_items li ON li.sha256 = d.sha256
            WHERE chunks_fts MATCH ?1
              AND li.trashed_at IS NULL
              AND (?2 IS NULL OR LOWER(li.document_type) = LOWER(?2))
              AND (?3 IS NULL OR li.starred = ?3)
              AND (?4 IS NULL OR li.year >= ?4)
              AND (?5 IS NULL OR li.year <= ?5)
              AND (?6 IS NULL OR LOWER(COALESCE(li.authors_json, '')) LIKE '%' || LOWER(?6) || '%')
              AND (?7 IS NULL OR EXISTS (
                  SELECT 1 FROM item_tags it
                  JOIN tags t ON t.id = it.tag_id
                  WHERE it.item_id = li.id AND LOWER(t.name) = LOWER(?7)
              ))
              AND (?8 IS NULL OR EXISTS (
                  SELECT 1 FROM item_collections ic
                  WHERE ic.item_id = li.id AND ic.collection_id = ?8
              ))
            ORDER BY rank ASC
            LIMIT ?9
        "#;

        let mut stmt = conn.prepare(chunks_sql)?;
        let rows = stmt.query_map(
            rusqlite::params![
                &req.query,
                doc_type,
                starred,
                req.filter.year_min,
                req.filter.year_max,
                author,
                tag,
                req.filter.collection_id,
                cap as i64,
            ],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, f64>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, String>(5)?,
                ))
            },
        )?;

        for row in rows {
            let (chunk_id, section, raw_snippet, rank, item_id, title) = row?;
            let snippet = raw_snippet.as_deref().and_then(parse_fts5_snippet);
            let bm25_score = rank.abs();

            matches.push(SearchMatchResult {
                item_id,
                chunk_id: Some(chunk_id),
                entity_kind: "chunk".to_string(),
                title,
                section,
                matched_field: "body".to_string(),
                snippet,
                score: bm25_score,
                score_components: SearchScoreComponents {
                    bm25: bm25_score,
                    fulltext: bm25_score,
                    ..Default::default()
                },
                page_start: None,
                page_end: None,
                source_locator: Some(format!("chunk:{}", chunk_id)),
            });
        }
    }

    // Sort ascending by rank/score
    matches.sort_by(|a, b| {
        a.score
            .partial_cmp(&b.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let total = matches.len();
    let candidate_limited = total >= cap;

    let paged_matches = if offset < matches.len() {
        matches.into_iter().skip(offset).take(limit).collect()
    } else {
        Vec::new()
    };

    let has_more = offset + limit < total;

    Ok(SearchResult {
        matches: paged_matches,
        total,
        limit,
        offset,
        page: PageInfo { limit, offset },
        has_more,
        candidate_limited,
    })
}

pub fn rebuild_fts(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(
        r#"
        INSERT INTO items_fts(items_fts) VALUES ('rebuild');
        INSERT INTO chunks_fts(chunks_fts) VALUES ('rebuild');
        "#,
    )?;
    Ok(())
}
