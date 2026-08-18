use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::library::{get_item, update_item_versioned, LibraryItem, LibraryItemInput};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DedupCandidate {
    pub primary_item: LibraryItem,
    pub duplicate_item: LibraryItem,
    pub match_reason: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DedupResult {
    pub merged_count: usize,
    pub merged_ids: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateFile {
    pub external_file_id: i64,
    pub role: String,
    pub name: String,
    pub path: String,
    pub storage_kind: String,
    pub state: String,
    pub sha256: String,
    pub size: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateReview {
    pub id: i64,
    pub left: LibraryItem,
    pub right: LibraryItem,
    pub match_reason: String,
    pub status: String,
    pub decision: Option<String>,
    pub left_version: i64,
    pub right_version: i64,
    pub left_files: Vec<DuplicateFile>,
    pub right_files: Vec<DuplicateFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateResolutionRequest {
    pub review_id: i64,
    pub decision: String, // "keep_left", "keep_right", "keep_both"
    pub confirm: bool,
    pub expected_left_version: i64,
    pub expected_right_version: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateResolutionResult {
    pub review: DuplicateReview,
    pub operation_id: Option<String>,
    pub trashed_paths: Vec<String>,
}

pub fn normalize_title(title: &str) -> String {
    title
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

pub fn check_match(a: &LibraryItem, b: &LibraryItem) -> Option<String> {
    // 1. Exact DOI match
    if let (Some(d1), Some(d2)) = (&a.doi, &b.doi) {
        if !d1.trim().is_empty() && d1.trim().eq_ignore_ascii_case(d2.trim()) {
            return Some(format!("DOI match: {d1}"));
        }
    }

    // 2. Exact ISBN match
    if let (Some(i1), Some(i2)) = (&a.isbn, &b.isbn) {
        if !i1.trim().is_empty() && i1.trim().eq_ignore_ascii_case(i2.trim()) {
            return Some(format!("ISBN match: {i1}"));
        }
    }

    // 3. Exact PMID match
    if let (Some(p1), Some(p2)) = (&a.pmid, &b.pmid) {
        if !p1.trim().is_empty() && p1.trim() == p2.trim() {
            return Some(format!("PMID match: {p1}"));
        }
    }

    // 4. Exact arXiv match
    if let (Some(ar1), Some(ar2)) = (&a.arxiv_id, &b.arxiv_id) {
        if !ar1.trim().is_empty() && ar1.trim().eq_ignore_ascii_case(ar2.trim()) {
            return Some(format!("arXiv ID match: {ar1}"));
        }
    }

    // 5. Exact PMCID match
    if let (Some(pmc1), Some(pmc2)) = (&a.pmcid, &b.pmcid) {
        if !pmc1.trim().is_empty() && pmc1.trim() == pmc2.trim() {
            return Some(format!("PMCID match: {pmc1}"));
        }
    }

    // 6. SHA-256 match
    if let (Some(s1), Some(s2)) = (&a.sha256, &b.sha256) {
        if !s1.trim().is_empty() && s1.trim().eq_ignore_ascii_case(s2.trim()) {
            return Some(format!("SHA-256 match: {s1}"));
        }
    }

    // 7. Normalized Title + Year match
    let norm_a = normalize_title(&a.title);
    let norm_b = normalize_title(&b.title);
    if !norm_a.is_empty() && norm_a == norm_b {
        if let (Some(y1), Some(y2)) = (a.year, b.year) {
            if y1 == y2 {
                return Some(format!("Title+Year match: {} ({y1})", a.title));
            }
        }
    }

    None
}

pub fn find_duplicates(conn: &Connection) -> Result<Vec<DedupCandidate>, AppError> {
    let items = crate::library::list_items(
        conn,
        crate::library::Pagination {
            limit: 5000,
            offset: 0,
        },
    )?;

    let mut candidates = Vec::new();

    for i in 0..items.len() {
        for j in (i + 1)..items.len() {
            if let Some(reason) = check_match(&items[i], &items[j]) {
                candidates.push(DedupCandidate {
                    primary_item: items[i].clone(),
                    duplicate_item: items[j].clone(),
                    match_reason: reason,
                });
            }
        }
    }

    Ok(candidates)
}

pub fn preview_duplicate_reviews(
    conn: &mut Connection,
    limit: usize,
) -> Result<Vec<DuplicateReview>, AppError> {
    let candidates = find_duplicates(conn)?;
    let limit_clamped = if limit == 0 { 50 } else { limit.min(500) };

    let mut reviews = Vec::new();

    for (idx, cand) in candidates.into_iter().take(limit_clamped).enumerate() {
        let left = cand.primary_item;
        let right = cand.duplicate_item;

        let left_id = left.id.min(right.id);
        let right_id = left.id.max(right.id);

        conn.execute(
            r#"INSERT OR IGNORE INTO duplicate_reviews (
                left_item_id, right_item_id, left_version, right_version,
                left_sha256, right_sha256, match_reason, status
            ) VALUES (?, ?, ?, ?, ?, ?, ?, 'pending');"#,
            params![
                left_id,
                right_id,
                left.version,
                right.version,
                left.sha256,
                right.sha256,
                cand.match_reason,
            ],
        )?;

        let review_id: i64 = conn
            .query_row(
                "SELECT id FROM duplicate_reviews WHERE left_item_id = ? AND right_item_id = ?",
                params![left_id, right_id],
                |r| r.get(0),
            )
            .unwrap_or(idx as i64 + 1);

        reviews.push(DuplicateReview {
            id: review_id,
            left: if left.id == left_id {
                left.clone()
            } else {
                right.clone()
            },
            right: if right.id == right_id {
                right.clone()
            } else {
                left.clone()
            },
            match_reason: cand.match_reason,
            status: "pending".to_string(),
            decision: None,
            left_version: left.version,
            right_version: right.version,
            left_files: Vec::new(),
            right_files: Vec::new(),
        });
    }

    Ok(reviews)
}

pub fn get_duplicate_review(
    conn: &Connection,
    id: i64,
) -> Result<Option<DuplicateReview>, AppError> {
    let row = conn
        .query_row(
            "SELECT left_item_id, right_item_id, match_reason, status, decision, left_version, right_version FROM duplicate_reviews WHERE id = ?",
            params![id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, i64>(6)?,
                ))
            },
        )
        .optional()?;

    let Some((left_id, right_id, match_reason, status, decision, left_version, right_version)) =
        row
    else {
        return Ok(None);
    };

    let Some(left) = get_item(conn, left_id)? else {
        return Err(AppError::NotFound(format!("item {left_id}")));
    };
    let Some(right) = get_item(conn, right_id)? else {
        return Err(AppError::NotFound(format!("item {right_id}")));
    };

    Ok(Some(DuplicateReview {
        id,
        left,
        right,
        match_reason,
        status,
        decision,
        left_version,
        right_version,
        left_files: Vec::new(),
        right_files: Vec::new(),
    }))
}

pub fn list_duplicate_reviews(
    conn: &Connection,
    status: Option<&str>,
    limit: usize,
) -> Result<Vec<DuplicateReview>, AppError> {
    let limit = if limit == 0 { 100 } else { limit.min(1000) };
    let status = status.map(str::trim).filter(|value| !value.is_empty());
    let ids: Vec<i64> = if let Some(status) = status {
        let mut stmt = conn.prepare(
            "SELECT id FROM duplicate_reviews WHERE status = ? ORDER BY updated_at DESC, id DESC LIMIT ?",
        )?;
        let rows = stmt.query_map(params![status, limit as i64], |row| row.get(0))?;
        rows.collect::<Result<Vec<_>, _>>()?
    } else {
        let mut stmt = conn.prepare(
            "SELECT id FROM duplicate_reviews ORDER BY updated_at DESC, id DESC LIMIT ?",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| row.get(0))?;
        rows.collect::<Result<Vec<_>, _>>()?
    };

    let mut reviews = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(review) = get_duplicate_review(conn, id)? {
            reviews.push(review);
        }
    }
    Ok(reviews)
}

pub fn resolve_duplicate_review(
    conn: &mut Connection,
    req: DuplicateResolutionRequest,
) -> Result<DuplicateResolutionResult, AppError> {
    if !req.confirm {
        return Err(AppError::ConfirmationRequired);
    }

    let (left_id, right_id, status): (i64, i64, String) = conn.query_row(
        "SELECT left_item_id, right_item_id, status FROM duplicate_reviews WHERE id = ?",
        params![req.review_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;

    if status != "pending" {
        return Err(AppError::Conflict(format!(
            "review {} has already been resolved ({status})",
            req.review_id
        )));
    }

    let left =
        get_item(conn, left_id)?.ok_or_else(|| AppError::NotFound(format!("item {left_id}")))?;
    let right =
        get_item(conn, right_id)?.ok_or_else(|| AppError::NotFound(format!("item {right_id}")))?;

    if left.version != req.expected_left_version || right.version != req.expected_right_version {
        return Err(AppError::Conflict(
            "item version mismatch since preview".to_string(),
        ));
    }

    match req.decision.as_str() {
        "keep_left" => {
            merge_items(conn, left_id, right_id)?;
        }
        "keep_right" => {
            merge_items(conn, right_id, left_id)?;
        }
        "keep_both" => {
            // Leave both items intact
        }
        _ => {
            return Err(AppError::InvalidInput(format!(
                "invalid duplicate resolution decision: {}",
                req.decision
            )))
        }
    }

    conn.execute(
        r#"UPDATE duplicate_reviews SET
            status = 'resolved',
            decision = ?,
            updated_at = CURRENT_TIMESTAMP
        WHERE id = ?;"#,
        params![req.decision, req.review_id],
    )?;

    let review = DuplicateReview {
        id: req.review_id,
        left,
        right,
        match_reason: "resolved".to_string(),
        status: "resolved".to_string(),
        decision: Some(req.decision),
        left_version: req.expected_left_version,
        right_version: req.expected_right_version,
        left_files: Vec::new(),
        right_files: Vec::new(),
    };

    Ok(DuplicateResolutionResult {
        review,
        operation_id: None,
        trashed_paths: Vec::new(),
    })
}

pub fn merge_items(
    conn: &mut Connection,
    primary_id: i64,
    duplicate_id: i64,
) -> Result<LibraryItem, AppError> {
    if primary_id == duplicate_id {
        return Err(AppError::InvalidInput(
            "cannot merge item into itself".to_string(),
        ));
    }

    let prim = get_item(conn, primary_id)?
        .ok_or_else(|| AppError::NotFound(format!("primary item {primary_id}")))?;
    let dupe = get_item(conn, duplicate_id)?
        .ok_or_else(|| AppError::NotFound(format!("duplicate item {duplicate_id}")))?;

    let mut merged_input = LibraryItemInput {
        sha256: prim.sha256.or(dupe.sha256),
        document_type: Some(prim.document_type),
        title: prim.title,
        authors: if prim.authors.is_empty() {
            dupe.authors
        } else {
            prim.authors
        },
        year: prim.year.or(dupe.year),
        doi: prim.doi.or(dupe.doi),
        isbn: prim.isbn.or(dupe.isbn),
        arxiv_id: prim.arxiv_id.or(dupe.arxiv_id),
        pmid: prim.pmid.or(dupe.pmid),
        pmcid: prim.pmcid.or(dupe.pmcid),
        abstract_text: prim.abstract_text.or(dupe.abstract_text),
        journal: prim.journal.or(dupe.journal),
        volume: prim.volume.or(dupe.volume),
        issue: prim.issue.or(dupe.issue),
        pages: prim.pages.or(dupe.pages),
        publisher: prim.publisher.or(dupe.publisher),
        url: prim.url.or(dupe.url),
        starred: Some(prim.starred || dupe.starred),
        tags: None,
        expected_version: Some(prim.version),
    };

    let tx = conn.transaction()?;

    // Re-link notes
    tx.execute(
        "UPDATE notes SET item_id = ? WHERE item_id = ?;",
        params![primary_id, duplicate_id],
    )?;

    // Re-link annotations
    tx.execute(
        "UPDATE annotations SET item_id = ? WHERE item_id = ?;",
        params![primary_id, duplicate_id],
    )?;

    // Re-link tags
    tx.execute(
        "UPDATE OR IGNORE item_tags SET item_id = ? WHERE item_id = ?;",
        params![primary_id, duplicate_id],
    )?;
    tx.execute(
        "DELETE FROM item_tags WHERE item_id = ?;",
        params![duplicate_id],
    )?;

    // Re-link collections
    tx.execute(
        "UPDATE OR IGNORE item_collections SET item_id = ? WHERE item_id = ?;",
        params![primary_id, duplicate_id],
    )?;
    tx.execute(
        "DELETE FROM item_collections WHERE item_id = ?;",
        params![duplicate_id],
    )?;

    // Re-link citations
    tx.execute(
        "UPDATE OR IGNORE citation_edges SET citing_item_id = ? WHERE citing_item_id = ? AND cited_item_id != ?;",
        params![primary_id, duplicate_id, primary_id],
    )?;
    tx.execute(
        "UPDATE OR IGNORE citation_edges SET cited_item_id = ? WHERE cited_item_id = ? AND citing_item_id != ?;",
        params![primary_id, duplicate_id, primary_id],
    )?;
    tx.execute(
        "DELETE FROM citation_edges WHERE citing_item_id = ? OR cited_item_id = ?;",
        params![duplicate_id, duplicate_id],
    )?;

    // Re-link attachments
    tx.execute(
        "UPDATE attachments SET item_id = ? WHERE item_id = ?;",
        params![primary_id, duplicate_id],
    )?;

    // Delete duplicate item
    tx.execute(
        "DELETE FROM library_items WHERE id = ?;",
        params![duplicate_id],
    )?;

    tx.commit()?;

    // Update primary item
    merged_input.expected_version = None;
    let updated = update_item_versioned(conn, primary_id, merged_input, None)?;
    Ok(updated)
}

pub fn run_auto_dedup(conn: &mut Connection) -> Result<DedupResult, AppError> {
    let candidates = find_duplicates(conn)?;
    let mut merged_count = 0;
    let mut merged_ids = Vec::new();

    for cand in candidates {
        // Automatically merge if strong identifier matches
        if cand.match_reason.starts_with("DOI")
            || cand.match_reason.starts_with("arXiv")
            || cand.match_reason.starts_with("PMID")
            || cand.match_reason.starts_with("SHA-256")
        {
            let prim_id = cand.primary_item.id;
            let dupe_id = cand.duplicate_item.id;

            if merge_items(conn, prim_id, dupe_id).is_ok() {
                merged_count += 1;
                merged_ids.push(dupe_id);
            }
        }
    }

    Ok(DedupResult {
        merged_count,
        merged_ids,
    })
}
