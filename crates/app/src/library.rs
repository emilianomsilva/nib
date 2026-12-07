use base64::Engine;
use nib_codec::empty_canonical_metadata;
use nib_etl::metadata::{CanonicalMetadata, DocumentType, FieldProvenance};
use nib_storage::{
    LibraryQuery as StorageLibraryQuery, LibraryQueryCursor, SortField, SortOrder, StorageReader,
};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pagination {
    pub limit: usize,
    pub offset: usize,
}

impl Default for Pagination {
    fn default() -> Self {
        Self {
            limit: 50,
            offset: 0,
        }
    }
}

impl Pagination {
    pub fn normalize(self) -> (usize, usize) {
        let limit = if self.limit == 0 {
            50
        } else if self.limit > 500 {
            500
        } else {
            self.limit
        };
        (limit, self.offset)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemPage {
    pub items: Vec<LibraryItem>,
    pub next_after: Option<i64>,
    pub has_more: bool,
}

/// Validated keyset query for the interactive library endpoint.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LibraryQuery {
    pub limit: usize,
    pub cursor: Option<String>,
    pub sort: Option<String>,
    pub direction: Option<String>,
    pub document_type: Option<String>,
    pub author: Option<String>,
    pub year_min: Option<i64>,
    pub year_max: Option<i64>,
    pub tag: Option<String>,
    pub collection_id: Option<i64>,
    pub starred: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryPage {
    pub items: Vec<LibraryItem>,
    pub next_cursor: Option<String>,
    pub has_more: bool,
    #[serde(default)]
    pub total_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CursorPayload {
    version: u8,
    query_hash: String,
    sort: String,
    direction: String,
    string_value: Option<String>,
    int_value: Option<i64>,
    year_null: bool,
    id: i64,
}

impl LibraryQuery {
    pub fn normalize(mut self) -> Result<Self, AppError> {
        self.limit = match self.limit {
            0 => 50,
            n if n <= 500 => n,
            _ => {
                return Err(AppError::InvalidInput(
                    "limit must be between 1 and 500".to_string(),
                ))
            }
        };
        let sort = self
            .sort
            .take()
            .unwrap_or_else(|| "id".to_string())
            .to_ascii_lowercase();
        self.sort = Some(if sort == "type" {
            "document_type".to_string()
        } else {
            sort
        });
        if !matches!(
            self.sort.as_deref(),
            Some(
                "id" | "title"
                    | "author"
                    | "year"
                    | "document_type"
                    | "journal"
                    | "publisher"
                    | "created_at"
                    | "updated_at"
            )
        ) {
            return Err(AppError::InvalidInput("unsupported sort field".to_string()));
        }
        let direction = self
            .direction
            .take()
            .unwrap_or_else(|| "asc".to_string())
            .to_ascii_lowercase();
        if direction != "asc" && direction != "desc" {
            return Err(AppError::InvalidInput(
                "direction must be asc or desc".to_string(),
            ));
        }
        self.direction = Some(direction);
        self.document_type = self
            .document_type
            .map(|v| v.trim().to_ascii_lowercase())
            .filter(|v| !v.is_empty());
        self.author = self
            .author
            .map(|v| v.trim().to_ascii_lowercase())
            .filter(|v| !v.is_empty());
        self.tag = self
            .tag
            .map(|v| v.trim().to_ascii_lowercase())
            .filter(|v| !v.is_empty());
        if self
            .year_min
            .zip(self.year_max)
            .is_some_and(|(min, max)| min > max)
        {
            return Err(AppError::InvalidInput(
                "year_min must not exceed year_max".to_string(),
            ));
        }
        if self.collection_id.is_some_and(|id| id <= 0) {
            return Err(AppError::InvalidInput(
                "collection_id must be positive".to_string(),
            ));
        }
        if let Some(cursor) = &self.cursor {
            if cursor.len() > 4096 {
                return Err(AppError::InvalidInput("cursor is too long".to_string()));
            }
            let _ = decode_cursor(&self, cursor)?;
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryItem {
    pub id: i64,
    pub sha256: Option<String>,
    pub document_type: String,
    pub title: String,
    pub authors: Vec<String>,
    pub year: Option<i32>,
    pub doi: Option<String>,
    pub isbn: Option<String>,
    pub arxiv_id: Option<String>,
    pub pmid: Option<String>,
    pub pmcid: Option<String>,
    pub abstract_text: Option<String>,
    pub journal: Option<String>,
    pub volume: Option<String>,
    pub issue: Option<String>,
    pub pages: Option<String>,
    pub publisher: Option<String>,
    pub url: Option<String>,
    pub starred: bool,
    pub tags: Vec<String>,
    pub version: i64,
    pub created_at: String,
    pub updated_at: String,
    pub canonical_json: Option<String>,
    pub provenance_json: Option<String>,
    pub field_locks_json: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LibraryItemInput {
    pub sha256: Option<String>,
    pub document_type: Option<String>,
    pub title: String,
    pub authors: Vec<String>,
    pub year: Option<i32>,
    pub doi: Option<String>,
    pub isbn: Option<String>,
    pub arxiv_id: Option<String>,
    pub pmid: Option<String>,
    pub pmcid: Option<String>,
    pub abstract_text: Option<String>,
    pub journal: Option<String>,
    pub volume: Option<String>,
    pub issue: Option<String>,
    pub pages: Option<String>,
    pub publisher: Option<String>,
    pub url: Option<String>,
    pub starred: Option<bool>,
    pub tags: Option<Vec<String>>,
    pub expected_version: Option<i64>,
}

pub fn map_row_to_item(row: &Row) -> Result<LibraryItem, rusqlite::Error> {
    let authors_json: Option<String> = row.get(4)?;
    let authors: Vec<String> = authors_json
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();

    let tags_raw: String = row.get::<_, Option<String>>(18)?.unwrap_or_default();
    let tags: Vec<String> = tags_raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect();

    Ok(LibraryItem {
        id: row.get(0)?,
        sha256: row.get(1)?,
        document_type: row.get(2)?,
        title: row.get(3)?,
        authors,
        year: row.get(5)?,
        doi: row.get(6)?,
        isbn: row.get(7)?,
        arxiv_id: row.get(8)?,
        pmid: row.get(9)?,
        pmcid: row.get(10)?,
        abstract_text: row.get(11)?,
        journal: row.get(12)?,
        volume: row.get(13)?,
        issue: row.get(14)?,
        pages: row.get(15)?,
        publisher: row.get(16)?,
        url: row.get(17)?,
        starred: row.get::<_, i64>(19)? == 1,
        tags,
        version: row.get::<_, Option<i64>>(20)?.unwrap_or(1),
        created_at: row.get(21)?,
        updated_at: row.get(22)?,
        canonical_json: row.get(23)?,
        provenance_json: row.get(24)?,
        field_locks_json: row.get(25)?,
    })
}

const SELECT_ITEM_SQL: &str = r#"
SELECT id, sha256, document_type, title, authors_json, year,
       doi, isbn, arxiv_id, pmid, pmcid, abstract_text, journal,
       volume, issue, pages, publisher, url, tags, starred,
       version, created_at, updated_at, canonical_json, provenance_json, field_locks_json
FROM library_items
"#;

pub fn get_item(conn: &Connection, id: i64) -> Result<Option<LibraryItem>, AppError> {
    let sql = format!("{SELECT_ITEM_SQL} WHERE id = ?");
    let item = conn
        .query_row(&sql, params![id], map_row_to_item)
        .optional()?;
    Ok(item)
}

pub fn get_item_by_sha256(
    conn: &Connection,
    sha256: &str,
) -> Result<Option<LibraryItem>, AppError> {
    let sql = format!("{SELECT_ITEM_SQL} WHERE sha256 = ?");
    let item = conn
        .query_row(&sql, params![sha256], map_row_to_item)
        .optional()?;
    Ok(item)
}

pub fn list_items(conn: &Connection, pagination: Pagination) -> Result<Vec<LibraryItem>, AppError> {
    let (limit, offset) = pagination.normalize();
    let sql = format!("{SELECT_ITEM_SQL} WHERE trashed_at IS NULL ORDER BY updated_at DESC, id DESC LIMIT ? OFFSET ?");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![limit as i64, offset as i64], map_row_to_item)?;

    let mut items = Vec::new();
    for r in rows {
        items.push(r?);
    }
    Ok(items)
}

pub fn list_items_page(
    conn: &Connection,
    after_id: i64,
    limit: usize,
) -> Result<ItemPage, AppError> {
    let limit_clamped = limit.clamp(1, 500);
    let fetch_limit = limit_clamped + 1;

    let sql = if after_id > 0 {
        format!("{SELECT_ITEM_SQL} WHERE trashed_at IS NULL AND id < ? ORDER BY id DESC LIMIT ?")
    } else {
        format!("{SELECT_ITEM_SQL} WHERE trashed_at IS NULL ORDER BY id DESC LIMIT ?")
    };

    let mut stmt = conn.prepare(&sql)?;
    let rows = if after_id > 0 {
        stmt.query_map(params![after_id, fetch_limit as i64], map_row_to_item)?
    } else {
        stmt.query_map(params![fetch_limit as i64], map_row_to_item)?
    };

    let mut items = Vec::new();
    for r in rows {
        items.push(r?);
    }

    let has_more = items.len() > limit_clamped;
    if has_more {
        items.pop();
    }
    let next_after = items.last().map(|it| it.id);

    Ok(ItemPage {
        items,
        next_after,
        has_more,
    })
}

pub fn query_items(conn: &Connection, query: LibraryQuery) -> Result<LibraryPage, AppError> {
    let query = query.normalize()?;
    let sort = SortField::from_str_loose(query.sort.as_deref().unwrap_or("id"));
    let order = SortOrder::from_str_loose(query.direction.as_deref().unwrap_or("asc"));
    let cursor = query
        .cursor
        .as_deref()
        .map(|raw| decode_cursor(&query, raw))
        .transpose()?;
    let storage_query = StorageLibraryQuery {
        limit: query.limit,
        sort,
        order,
        document_type: query.document_type.clone(),
        author: query.author.clone(),
        year_min: query.year_min,
        year_max: query.year_max,
        tag: query.tag.clone(),
        collection_id: query.collection_id,
        starred: query.starred,
        cursor,
    };
    let page = StorageReader::new(conn).query_items(&storage_query)?;
    let items: Vec<LibraryItem> = page
        .items
        .iter()
        .map(record_to_item)
        .collect::<Result<_, _>>()?;
    let next_cursor = if page.has_more {
        items
            .last()
            .map(|item| encode_cursor(&query, item, sort))
            .transpose()?
    } else {
        None
    };
    Ok(LibraryPage {
        items,
        next_cursor,
        has_more: page.has_more,
        total_count: page.total_count,
    })
}

fn record_to_item(record: &nib_storage::LibraryItemRecord) -> Result<LibraryItem, AppError> {
    let authors = record
        .authors_json
        .as_deref()
        .and_then(|raw| serde_json::from_str(raw).ok())
        .unwrap_or_default();
    Ok(LibraryItem {
        id: record.id,
        sha256: record.sha256.clone(),
        document_type: record.document_type.clone(),
        title: record.title.clone(),
        authors,
        year: record.year.map(|year| year as i32),
        doi: record.doi.clone(),
        isbn: record.isbn.clone(),
        arxiv_id: record.arxiv_id.clone(),
        pmid: record.pmid.clone(),
        pmcid: record.pmcid.clone(),
        abstract_text: record.abstract_text.clone(),
        journal: record.journal.clone(),
        volume: record.volume.clone(),
        issue: record.issue.clone(),
        pages: record.pages.clone(),
        publisher: record.publisher.clone(),
        url: record.url.clone(),
        starred: record.starred,
        tags: record
            .tags
            .split(',')
            .map(str::trim)
            .filter(|tag| !tag.is_empty())
            .map(ToString::to_string)
            .collect(),
        version: record.version,
        created_at: record.created_at.clone(),
        updated_at: record.updated_at.clone(),
        canonical_json: record.canonical_json.clone(),
        provenance_json: Some(record.provenance_json.clone()),
        field_locks_json: Some(record.field_locks_json.clone()),
    })
}

fn query_fingerprint(query: &LibraryQuery) -> String {
    let payload = serde_json::json!({
        "sort": query.sort,
        "direction": query.direction,
        "document_type": query.document_type,
        "author": query.author,
        "year_min": query.year_min,
        "year_max": query.year_max,
        "tag": query.tag,
        "collection_id": query.collection_id,
        "starred": query.starred,
    });
    let mut hasher = Sha256::new();
    hasher.update(payload.to_string().as_bytes());
    hex::encode(hasher.finalize())
}

fn decode_cursor(query: &LibraryQuery, raw: &str) -> Result<LibraryQueryCursor, AppError> {
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(raw)
        .map_err(|_| AppError::InvalidInput("cursor is not valid base64".to_string()))?;
    let payload: CursorPayload = serde_json::from_slice(&bytes)
        .map_err(|_| AppError::InvalidInput("cursor is not valid JSON".to_string()))?;
    if payload.version != 1
        || payload.query_hash != query_fingerprint(query)
        || payload.sort != query.sort.as_deref().unwrap_or("id")
        || payload.direction != query.direction.as_deref().unwrap_or("asc")
        || payload.id <= 0
    {
        return Err(AppError::InvalidInput(
            "cursor does not match this library query".to_string(),
        ));
    }
    Ok(LibraryQueryCursor {
        string_value: payload.string_value,
        int_value: payload.int_value,
        year_null: payload.year_null,
        id: payload.id,
    })
}

fn encode_cursor(
    query: &LibraryQuery,
    item: &LibraryItem,
    sort: SortField,
) -> Result<String, AppError> {
    let (string_value, int_value, year_null) = match sort {
        SortField::Id => (None, Some(item.id), false),
        SortField::Year => (
            item.year.map(|_| String::new()),
            item.year.map(i64::from),
            item.year.is_none(),
        ),
        SortField::Title => (Some(item.title.to_ascii_lowercase()), None, false),
        SortField::Author => (
            Some(
                item.authors
                    .first()
                    .cloned()
                    .unwrap_or_default()
                    .to_ascii_lowercase(),
            ),
            None,
            false,
        ),
        SortField::DocumentType => (Some(item.document_type.to_ascii_lowercase()), None, false),
        SortField::Journal => (
            Some(
                item.journal
                    .clone()
                    .unwrap_or_default()
                    .to_ascii_lowercase(),
            ),
            None,
            false,
        ),
        SortField::Publisher => (
            Some(
                item.publisher
                    .clone()
                    .unwrap_or_default()
                    .to_ascii_lowercase(),
            ),
            None,
            false,
        ),
        SortField::CreatedAt => (Some(item.created_at.clone()), None, false),
        SortField::UpdatedAt => (Some(item.updated_at.clone()), None, false),
    };
    let payload = CursorPayload {
        version: 1,
        query_hash: query_fingerprint(query),
        sort: query.sort.clone().unwrap_or_else(|| "id".to_string()),
        direction: query.direction.clone().unwrap_or_else(|| "asc".to_string()),
        string_value,
        int_value,
        year_null,
        id: item.id,
    };
    let raw = serde_json::to_vec(&payload)?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(raw))
}

pub fn create_item(
    conn: &mut Connection,
    input: LibraryItemInput,
) -> Result<LibraryItem, AppError> {
    let canonical = canonical_from_input(&input);
    create_item_with_canonical(conn, input, &canonical)
}

pub fn create_item_with_canonical(
    conn: &mut Connection,
    input: LibraryItemInput,
    canonical: &CanonicalMetadata,
) -> Result<LibraryItem, AppError> {
    if input.title.trim().is_empty() {
        return Err(AppError::InvalidInput("title is required".to_string()));
    }

    let authors_json = serde_json::to_string(&input.authors)?;
    let canonical_json = serde_json::to_string(canonical)?;
    let provenance_json = serde_json::to_string(&canonical.provenance)?;
    let doc_type = input
        .document_type
        .as_deref()
        .unwrap_or_else(|| DocumentType::Article.key());
    let starred_int = if input.starred.unwrap_or(false) { 1 } else { 0 };

    let tx = conn.transaction()?;

    tx.execute(
        r#"INSERT INTO library_items (
            sha256, document_type, title, authors_json, year,
            doi, isbn, arxiv_id, pmid, pmcid,
            abstract_text, journal, volume, issue,
            pages, publisher, url, starred, tags,
            version, canonical_json, provenance_json, field_locks_json
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, '', 1, ?, ?, '{}');"#,
        params![
            input.sha256,
            doc_type,
            input.title,
            authors_json,
            input.year,
            input.doi,
            input.isbn,
            input.arxiv_id,
            input.pmid,
            input.pmcid,
            input.abstract_text,
            input.journal,
            input.volume,
            input.issue,
            input.pages,
            input.publisher,
            input.url,
            starred_int,
            canonical_json,
            provenance_json,
        ],
    )?;

    let id = tx.last_insert_rowid();

    // Attach tags if provided
    if let Some(tags) = &input.tags {
        for tag_name in tags {
            let name_trimmed = tag_name.trim();
            if name_trimmed.is_empty() {
                continue;
            }
            tx.execute(
                "INSERT OR IGNORE INTO tags (name) VALUES (?);",
                params![name_trimmed],
            )?;
            let tag_id: i64 = tx.query_row(
                "SELECT id FROM tags WHERE name = ?",
                params![name_trimmed],
                |r| r.get(0),
            )?;
            tx.execute(
                "INSERT OR IGNORE INTO item_tags (item_id, tag_id) VALUES (?, ?);",
                params![id, tag_id],
            )?;
        }
    }

    tx.commit()?;

    get_item(conn, id)?.ok_or_else(|| AppError::NotFound(format!("item {id}")))
}

pub fn update_item_versioned(
    conn: &mut Connection,
    id: i64,
    input: LibraryItemInput,
    expected_version: Option<i64>,
) -> Result<LibraryItem, AppError> {
    let current = get_item(conn, id)?.ok_or_else(|| AppError::NotFound(format!("item {id}")))?;

    if let Some(expected) = expected_version.or(input.expected_version) {
        if current.version != expected {
            return Err(AppError::Conflict(format!(
                "item {id} version conflict: expected {expected}, current {}",
                current.version
            )));
        }
    }

    let authors_json = serde_json::to_string(&input.authors)?;
    let mut canonical = current
        .canonical_json
        .as_deref()
        .and_then(|s| serde_json::from_str::<CanonicalMetadata>(s).ok())
        .unwrap_or_else(|| canonical_from_item(&current));

    // Update canonical metadata from input
    canonical.title = input.title.clone();
    canonical.authors = input.authors.clone();
    canonical.year = input.year;
    canonical.doi = input.doi.clone();
    canonical.isbn = input.isbn.clone();
    canonical.arxiv_id = input.arxiv_id.clone();
    canonical.pmid = input.pmid.clone();
    canonical.pmcid = input.pmcid.clone();
    canonical.abstract_text = input.abstract_text.clone();
    canonical.journal = input.journal.clone();
    canonical.volume = input.volume.clone();
    canonical.issue = input.issue.clone();
    canonical.pages = input.pages.clone();
    canonical.publisher = input.publisher.clone();
    canonical.url = input.url.clone();
    if let Some(dt) = &input.document_type {
        canonical.source_type = Some(dt.clone());
    }

    let canonical_json = serde_json::to_string(&canonical)?;
    let provenance_json = serde_json::to_string(&canonical.provenance)?;
    let doc_type = input
        .document_type
        .unwrap_or_else(|| current.document_type.clone());
    let starred_int = if input.starred.unwrap_or(current.starred) {
        1
    } else {
        0
    };
    let new_version = current.version + 1;

    let tx = conn.transaction()?;

    let rows_affected = tx.execute(
        r#"UPDATE library_items SET
            document_type = ?, title = ?, authors_json = ?, year = ?,
            doi = ?, isbn = ?, arxiv_id = ?, pmid = ?, pmcid = ?,
            abstract_text = ?, journal = ?, volume = ?, issue = ?,
            pages = ?, publisher = ?, url = ?, starred = ?,
            version = ?, canonical_json = ?, provenance_json = ?,
            updated_at = CURRENT_TIMESTAMP
        WHERE id = ? AND version = ?;"#,
        params![
            doc_type,
            input.title,
            authors_json,
            input.year,
            input.doi,
            input.isbn,
            input.arxiv_id,
            input.pmid,
            input.pmcid,
            input.abstract_text,
            input.journal,
            input.volume,
            input.issue,
            input.pages,
            input.publisher,
            input.url,
            starred_int,
            new_version,
            canonical_json,
            provenance_json,
            id,
            current.version,
        ],
    )?;

    if rows_affected == 0 {
        return Err(AppError::Conflict(format!(
            "item {id} was modified concurrently"
        )));
    }

    // Update tags if provided
    if let Some(tags) = &input.tags {
        tx.execute("DELETE FROM item_tags WHERE item_id = ?;", params![id])?;
        for tag_name in tags {
            let name_trimmed = tag_name.trim();
            if name_trimmed.is_empty() {
                continue;
            }
            tx.execute(
                "INSERT OR IGNORE INTO tags (name) VALUES (?);",
                params![name_trimmed],
            )?;
            let tag_id: i64 = tx.query_row(
                "SELECT id FROM tags WHERE name = ?",
                params![name_trimmed],
                |r| r.get(0),
            )?;
            tx.execute(
                "INSERT OR IGNORE INTO item_tags (item_id, tag_id) VALUES (?, ?);",
                params![id, tag_id],
            )?;
        }
    }

    tx.commit()?;

    get_item(conn, id)?.ok_or_else(|| AppError::NotFound(format!("item {id}")))
}

pub fn delete_item(conn: &mut Connection, id: i64) -> Result<bool, AppError> {
    let tx = conn.transaction()?;
    let sha256: Option<Option<String>> = tx
        .query_row(
            "SELECT sha256 FROM library_items WHERE id = ?",
            params![id],
            |row| row.get(0),
        )
        .optional()?;
    let Some(sha256) = sha256 else {
        return Ok(false);
    };

    // Item-owned rows cascade from library_items; remove stale journal rows
    // separately because that table intentionally keeps item_id nullable.
    tx.execute(
        "DELETE FROM file_operation_journal WHERE item_id = ?",
        params![id],
    )?;
    tx.execute("DELETE FROM library_items WHERE id = ?", params![id])?;

    // Documents are the deduplication source of truth. Remove one only after
    // the item is gone and no other library item still references its hash.
    if let Some(sha256) = sha256 {
        tx.execute(
            "DELETE FROM documents
             WHERE sha256 = ?
               AND NOT EXISTS (SELECT 1 FROM library_items WHERE sha256 = ?)",
            params![sha256, sha256],
        )?;
    }

    tx.commit()?;
    Ok(true)
}

pub fn trash_item(conn: &mut Connection, id: i64) -> Result<bool, AppError> {
    Ok(conn.execute(
        "UPDATE library_items SET trashed_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP, version = version + 1 WHERE id = ? AND trashed_at IS NULL",
        params![id],
    )? > 0)
}

pub fn restore_item(conn: &mut Connection, id: i64) -> Result<bool, AppError> {
    Ok(conn.execute(
        "UPDATE library_items SET trashed_at = NULL, updated_at = CURRENT_TIMESTAMP, version = version + 1 WHERE id = ? AND trashed_at IS NOT NULL",
        params![id],
    )? > 0)
}

pub fn list_trashed_items(conn: &Connection) -> Result<Vec<LibraryItem>, AppError> {
    let sql =
        format!("{SELECT_ITEM_SQL} WHERE trashed_at IS NOT NULL ORDER BY trashed_at DESC, id DESC");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], map_row_to_item)?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

pub fn get_item_metadata(conn: &Connection, id: i64) -> Result<CanonicalMetadata, AppError> {
    let item = get_item(conn, id)?.ok_or_else(|| AppError::NotFound(format!("item {id}")))?;
    if let Some(c_json) = &item.canonical_json {
        if let Ok(meta) = serde_json::from_str::<CanonicalMetadata>(c_json) {
            return Ok(meta);
        }
    }
    Ok(canonical_from_item(&item))
}

pub fn update_item_metadata(
    conn: &mut Connection,
    id: i64,
    meta: &CanonicalMetadata,
    expected_version: Option<i64>,
) -> Result<(LibraryItem, CanonicalMetadata), AppError> {
    let current = get_item(conn, id)?.ok_or_else(|| AppError::NotFound(format!("item {id}")))?;

    if let Some(expected) = expected_version {
        if current.version != expected {
            return Err(AppError::Conflict(format!(
                "item {id} version conflict: expected {expected}, current {}",
                current.version
            )));
        }
    }

    let authors_json = serde_json::to_string(&meta.authors)?;
    let canonical_json = serde_json::to_string(meta)?;
    let provenance_json = serde_json::to_string(&meta.provenance)?;
    let doc_type = meta
        .source_type
        .as_deref()
        .unwrap_or(&current.document_type);
    let new_version = current.version + 1;

    let tx = conn.transaction()?;

    let rows_affected = tx.execute(
        r#"UPDATE library_items SET
            document_type = ?, title = ?, authors_json = ?, year = ?,
            doi = ?, isbn = ?, arxiv_id = ?, pmid = ?, pmcid = ?,
            abstract_text = ?, journal = ?, volume = ?, issue = ?,
            pages = ?, publisher = ?, url = ?,
            version = ?, canonical_json = ?, provenance_json = ?,
            updated_at = CURRENT_TIMESTAMP
        WHERE id = ? AND version = ?;"#,
        params![
            doc_type,
            meta.title,
            authors_json,
            meta.year,
            meta.doi,
            meta.isbn,
            meta.arxiv_id,
            meta.pmid,
            meta.pmcid,
            meta.abstract_text,
            meta.journal,
            meta.volume,
            meta.issue,
            meta.pages,
            meta.publisher,
            meta.url,
            new_version,
            canonical_json,
            provenance_json,
            id,
            current.version,
        ],
    )?;

    if rows_affected == 0 {
        return Err(AppError::Conflict(format!(
            "item {id} was modified concurrently"
        )));
    }

    tx.commit()?;

    let updated = get_item(conn, id)?.ok_or_else(|| AppError::NotFound(format!("item {id}")))?;
    Ok((updated, meta.clone()))
}

pub fn canonical_from_input(input: &LibraryItemInput) -> CanonicalMetadata {
    let mut metadata = empty_canonical_metadata();
    let mut provenance = std::collections::BTreeMap::new();
    metadata.title = input.title.clone();
    metadata.authors = input.authors.clone();
    metadata.year = input.year;
    metadata.doi = input.doi.clone();
    metadata.isbn = input.isbn.clone();
    metadata.arxiv_id = input.arxiv_id.clone();
    metadata.pmid = input.pmid.clone();
    metadata.pmcid = input.pmcid.clone();
    metadata.abstract_text = input.abstract_text.clone();
    metadata.journal = input.journal.clone();
    metadata.volume = input.volume.clone();
    metadata.issue = input.issue.clone();
    metadata.pages = input.pages.clone();
    metadata.publisher = input.publisher.clone();
    metadata.url = input.url.clone();
    metadata.source_type = input.document_type.clone();
    provenance.insert(
        "title".to_string(),
        FieldProvenance {
            source: "manual".to_string(),
            field: "title".to_string(),
        },
    );
    if !input.authors.is_empty() {
        provenance.insert(
            "authors".to_string(),
            FieldProvenance {
                source: "manual".to_string(),
                field: "authors".to_string(),
            },
        );
    }
    if input.doi.is_some() {
        provenance.insert(
            "doi".to_string(),
            FieldProvenance {
                source: "manual".to_string(),
                field: "doi".to_string(),
            },
        );
    }

    metadata.provenance = provenance;
    metadata
}

pub fn canonical_from_item(item: &LibraryItem) -> CanonicalMetadata {
    let mut metadata = empty_canonical_metadata();
    metadata.title = item.title.clone();
    metadata.authors = item.authors.clone();
    metadata.year = item.year;
    metadata.doi = item.doi.clone();
    metadata.isbn = item.isbn.clone();
    metadata.arxiv_id = item.arxiv_id.clone();
    metadata.pmid = item.pmid.clone();
    metadata.pmcid = item.pmcid.clone();
    metadata.abstract_text = item.abstract_text.clone();
    metadata.journal = item.journal.clone();
    metadata.volume = item.volume.clone();
    metadata.issue = item.issue.clone();
    metadata.pages = item.pages.clone();
    metadata.publisher = item.publisher.clone();
    metadata.url = item.url.clone();
    metadata.source_type = Some(item.document_type.clone());
    metadata
}
