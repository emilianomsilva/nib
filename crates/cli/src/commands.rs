use indicatif::{ProgressBar, ProgressStyle};
use nib_app::backup;
use nib_app::{
    AnnotationInput, CollectionInput, Config, DuplicateResolutionRequest, EnrichmentApplyRequest,
    EnrichmentPreviewRequest, ExportRequest, FilenameProposalApplyRequest,
    FilenameProposalPreviewRequest, ImportContentRequest, IndexOptions, IndexPipeline,
    IndexProgressEvent, IngestRequest, LibraryItemInput, LibraryQuery, NoteInput, Pagination,
    SearchFilter, SearchQuery, SearchScope, Service, ServiceImpl,
};
use nib_etl::metadata::CanonicalMetadata;
use std::fs;
use std::path::{Path, PathBuf};

pub fn open_service(
    db_path: &Path,
    data_dir: &Path,
    attachment_dir: &Path,
) -> Result<ServiceImpl, Box<dyn std::error::Error>> {
    fs::create_dir_all(data_dir)?;
    fs::create_dir_all(attachment_dir)?;
    let config = Config {
        data_dir: data_dir.to_path_buf(),
        database_path: db_path.to_path_buf(),
        index_database_path: data_dir.join("nib.index.db"),
        attachment_dir: attachment_dir.to_path_buf(),
        provider_cache_path: data_dir.join("cache"),
        lock_path: data_dir.join("nib.lock"),
        ..Config::default()
    };
    Ok(ServiceImpl::open(db_path, Some(config))?)
}

pub fn open_service_readonly(
    db_path: &Path,
    data_dir: &Path,
    attachment_dir: &Path,
) -> Result<ServiceImpl, Box<dyn std::error::Error>> {
    let config = Config {
        data_dir: data_dir.to_path_buf(),
        database_path: db_path.to_path_buf(),
        index_database_path: data_dir.join("nib.index.db"),
        attachment_dir: attachment_dir.to_path_buf(),
        provider_cache_path: data_dir.join("cache"),
        lock_path: data_dir.join("nib.lock"),
        ..Config::default()
    };
    if !db_path.exists() {
        if let Some(parent) = db_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        return Ok(ServiceImpl::open(db_path, Some(config))?);
    }
    Ok(ServiceImpl::open_readonly(db_path, Some(config))?)
}

fn emit<T: serde::Serialize>(
    value: &T,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("{}", serde_json::to_string_pretty(value)?);
    if !json_output {
        return Ok(());
    }
    Ok(())
}

pub fn handle_paths(data_dir: &Path, db_path: &Path, blob_dir: &Path, json_output: bool) {
    let value = serde_json::json!({
        "data_dir": data_dir,
        "database_path": db_path,
        "blob_dir": blob_dir,
    });
    if json_output {
        println!(
            "{}",
            serde_json::to_string_pretty(&value).unwrap_or_default()
        );
    } else {
        println!("Data directory: {}", data_dir.display());
        println!("Database path:  {}", db_path.display());
        println!("Blob directory:  {}", blob_dir.display());
    }
}

pub async fn handle_status(
    db_path: &Path,
    data_dir: &Path,
    lock_path: &Path,
    blob_dir: &Path,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service_readonly(db_path, data_dir, blob_dir)?;
    let health = service.health().await?;
    let value = serde_json::json!({
        "status": health.status,
        "version": health.version,
        "database_info": health.database_info,
        "etl_reachable": health.etl_reachable,
        "enrichment_available": health.enrichment_available,
        "lock_path": lock_path,
    });
    if json_output {
        emit(&value, true)?;
    } else {
        println!("Status:        {}", value["status"]);
        println!("Database:      {}", value["database_info"]["status"]);
        println!("Database path: {}", value["database_info"]["path"]);
        println!("Lock path:     {}", lock_path.display());
    }
    Ok(())
}

pub async fn handle_stats(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service_readonly(db_path, data_dir, blob_dir)?;
    let stats = service.stats().await?;
    if json_output {
        emit(&stats, true)?;
    } else {
        println!("============================================================");
        println!("                   NIB LIBRARY STATISTICS                  ");
        println!("============================================================");
        println!("Total library items:    {}", stats.total_items);
        println!("Total stored documents: {}", stats.total_documents);
        println!("Total fulltext chunks:  {}", stats.total_chunks);
        println!();
        println!("--- Processing & Chunking Status ---");
        println!("  Chunked (fulltext ready): {}", stats.chunked_items);
        println!("  Metadata only / pending:  {}", stats.metadata_only_items);
        if stats.failed_items > 0 {
            println!("  Failed chunking jobs:     {}", stats.failed_items);
        }
        println!();
        if !stats.by_type.is_empty() {
            println!("--- Breakdown by Document Type ---");
            for t in &stats.by_type {
                println!("  {:<24} {}", t.document_type, t.count);
            }
            println!();
        }
        if !stats.by_format.is_empty() {
            println!("--- Breakdown by File Format ---");
            for f in &stats.by_format {
                println!("  {:<24} {}", f.format, f.count);
            }
            println!();
        }
        if let (Some(earliest), Some(latest)) = (&stats.earliest_indexed, &stats.latest_indexed) {
            println!("--- Indexing Timeline ---");
            println!("  Earliest indexed: {}", earliest);
            println!("  Latest indexed:   {}", latest);
            println!();
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn handle_index(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    paths: &[PathBuf],
    no_enrich: bool,
    metadata_only: bool,
    force: bool,
    batch_size: usize,
    concurrency: Option<usize>,
    external: bool,
    verbose: u8,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if metadata_only {
        return handle_analyze(
            db_path,
            data_dir,
            blob_dir,
            paths,
            external,
            verbose,
            json_output,
        )
        .await;
    }
    let service = open_service(db_path, data_dir, blob_dir)?;
    let pipeline = IndexPipeline::new(Some(service.enricher()));
    let database = service.db();
    let mut db = database.lock().await;
    let attachment_dir = service.config().attachment_dir.clone();

    let pb = if !json_output {
        let bar = ProgressBar::new_spinner();
        bar.set_style(
            ProgressStyle::default_spinner()
                .tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏")
                .template("{spinner:.green} [{elapsed_precise}] {msg}")
                .unwrap_or_else(|_| ProgressStyle::default_spinner()),
        );
        bar.enable_steady_tick(std::time::Duration::from_millis(80));
        bar.set_message("Discovering documents...");
        Some(bar)
    } else {
        None
    };

    let pb_ref = pb.as_ref();
    let stats = pipeline
        .run_pipeline(
            db.conn_mut(),
            &attachment_dir,
            paths,
            IndexOptions {
                enrich: !no_enrich,
                force,
                batch_size,
                concurrency,
                external,
            },
            |event| {
                if let Some(bar) = pb_ref {
                    match event {
                        IndexProgressEvent::Discovered(count) => {
                            if verbose > 0 {
                                bar.println(format!(
                                    "[discover] Found {} candidate file(s)...",
                                    count
                                ));
                            }
                            bar.set_message(format!("Discovered {} files. Indexing...", count));
                        }
                        IndexProgressEvent::Skipped(count) => {
                            if verbose > 0 {
                                bar.println(format!(
                                    "[skip]     Skipping {} already indexed file(s)...",
                                    count
                                ));
                            }
                        }
                        IndexProgressEvent::Extracting(path) => {
                            if verbose > 0 {
                                bar.println(format!("[extract]  Extracting: {}", path.display()));
                            }
                            bar.set_message(format!(
                                "Extracting: {}",
                                path.file_name().unwrap_or_default().to_string_lossy()
                            ));
                        }
                        IndexProgressEvent::Enriching(title) => {
                            if verbose > 0 {
                                bar.println(format!("[enrich]   Enriching metadata: {}", title));
                            }
                            bar.set_message(format!("Enriching: {}", title));
                        }
                        IndexProgressEvent::Error(error) => {
                            if verbose > 0 {
                                bar.println(format!("[error]    {}", error));
                            }
                        }
                        IndexProgressEvent::BatchedWrite(count) => {
                            if verbose > 0 {
                                bar.println(format!(
                                    "[commit]   Saved batch of {} document(s) to SQLite...",
                                    count
                                ));
                            }
                            bar.set_message(format!("Committed batch of {} document(s)...", count));
                        }
                        IndexProgressEvent::Finished(_) => {}
                    }
                }
            },
        )
        .await?;

    if let Some(bar) = pb {
        bar.finish_and_clear();
    }

    if json_output {
        emit(&stats_to_json(&stats), true)?;
    } else {
        println!("Discovered: {}", stats.total_discovered);
        println!("Indexed:    {}", stats.indexed_documents);
        println!("Skipped:    {}", stats.skipped_documents);
        if stats.ignored_files > 0 {
            println!("Ignored:    {} (via .nib_ignore)", stats.ignored_files);
        }
        println!("Chunks:     {}", stats.indexed_chunks);
        println!("Mode:       {}", if external { "external" } else { "copy" });
        for error in stats.errors {
            eprintln!("warning: {error}");
        }
    }
    Ok(())
}

fn stats_to_json(stats: &nib_app::IndexStats) -> serde_json::Value {
    serde_json::json!({
        "total_discovered": stats.total_discovered,
        "indexed_documents": stats.indexed_documents,
        "skipped_documents": stats.skipped_documents,
        "ignored_files": stats.ignored_files,
        "indexed_chunks": stats.indexed_chunks,
        "errors": stats.errors,
    })
}

pub async fn handle_analyze(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    paths: &[PathBuf],
    external: bool,
    verbose: u8,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    let (files, ignored) = nib_app::discover_files(paths)?;
    if verbose > 0 && !json_output {
        println!("[analyze] Discovered {} candidate file(s)", files.len());
        if ignored > 0 {
            println!("[analyze] Skipped {ignored} file(s) via .nib_ignore");
        }
    }
    let mut results = Vec::new();
    for file in files {
        let name = file
            .path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("document")
            .to_string();
        if verbose > 0 && !json_output {
            println!("[analyze] Parsing metadata from: {}", file.path.display());
        }
        let res = service
            .analyze(IngestRequest {
                name,
                path: Some(file.path.to_string_lossy().into_owned()),
                content: None,
                external,
                no_enrich: true,
            })
            .await?;
        if verbose > 0 && !json_output {
            println!("  ↳ Title:   {}", res.title);
            println!(
                "  ↳ Type:    {}",
                res.metadata.source_type.as_deref().unwrap_or("document")
            );
            println!("  ↳ Authors: {}", res.metadata.authors.join(", "));
        }
        results.push(res);
    }
    if json_output {
        emit(&results, true)?;
    } else {
        println!("Analyzed {} document(s).", results.len());
    }
    Ok(())
}

fn scope_filter(scope: CliScope) -> SearchScope {
    match scope {
        CliScope::Items => SearchScope::Items,
        CliScope::Chunks => SearchScope::Chunks,
        CliScope::Both => SearchScope::Both,
    }
}

#[derive(Clone, Copy)]
pub enum CliScope {
    Items,
    Chunks,
    Both,
}

#[allow(clippy::too_many_arguments)]
pub async fn handle_search(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    query: &str,
    scope: CliScope,
    limit: usize,
    offset: usize,
    tag: Option<&str>,
    collection_id: Option<i64>,
    doc_type: Option<String>,
    starred: bool,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service_readonly(db_path, data_dir, blob_dir)?;
    let result = service
        .search(SearchQuery {
            query: query.to_string(),
            scope: scope_filter(scope),
            filter: SearchFilter {
                collection_id,
                tag: tag.map(ToString::to_string),
                document_type: doc_type,
                starred: starred.then_some(true),
                author: None,
                year_min: None,
                year_max: None,
            },
            page: Pagination { limit, offset },
        })
        .await?;
    if json_output {
        emit(&result, true)?;
    } else if result.matches.is_empty() {
        println!("No matching items found.");
    } else {
        println!(
            "{:<8} {:<8} {:<8} {:<40} {}",
            "KIND", "ITEM_ID", "SCORE", "TITLE", "MATCHED_FIELD"
        );
        for hit in result.matches {
            let title = if hit.title.chars().count() > 38 {
                let s: String = hit.title.chars().take(35).collect();
                format!("{}...", s)
            } else {
                hit.title
            };
            println!(
                "{:<8} {:<8} {:<8.4} {:<40} {}",
                hit.entity_kind, hit.item_id, hit.score, title, hit.matched_field
            );
            if let Some(snippet) = hit.snippet {
                println!("  ↳ {}", snippet.text);
            }
        }
    }
    Ok(())
}

fn print_items_table(items: &[nib_app::LibraryItem]) {
    println!(
        "{:<6} {:<18} {:<6} {:<40} {}",
        "ID", "TYPE", "YEAR", "TITLE", "AUTHORS"
    );
    for item in items {
        let year = item.year.map(|y| y.to_string()).unwrap_or_default();
        let authors = item.authors.join(", ");
        let title = if item.title.chars().count() > 38 {
            let s: String = item.title.chars().take(35).collect();
            format!("{}...", s)
        } else {
            item.title.clone()
        };
        println!(
            "{:<6} {:<18} {:<6} {:<40} {}",
            item.id, item.document_type, year, title, authors
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn handle_list(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    limit: usize,
    offset: usize,
    after_id: Option<i64>,
    all: bool,
    tag: Option<&str>,
    collection_id: Option<i64>,
    sort: Option<String>,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service_readonly(db_path, data_dir, blob_dir)?;

    if all {
        let mut all_items = Vec::new();
        let batch_size = 200;
        let mut cur_after = after_id.unwrap_or(0);
        loop {
            let page = service.list_items_page(cur_after, batch_size).await?;
            let count = page.items.len();
            if count == 0 {
                break;
            }
            cur_after = page.next_after.unwrap_or(0);
            all_items.extend(page.items);
            if !page.has_more {
                break;
            }
        }
        if json_output {
            emit(&all_items, true)?;
        } else if all_items.is_empty() {
            println!("No library items found.");
        } else {
            print_items_table(&all_items);
        }
        return Ok(());
    }

    if let Some(after) = after_id {
        let page = service.list_items_page(after, limit).await?;
        if json_output {
            emit(&page.items, true)?;
        } else if page.items.is_empty() {
            println!("No library items found.");
        } else {
            print_items_table(&page.items);
            if page.has_more {
                println!(
                    "\n(More items available: use --after {} to view next page)",
                    page.next_after.unwrap_or_default()
                );
            }
        }
        return Ok(());
    }

    let items = service
        .query_items(LibraryQuery {
            limit,
            cursor: None,
            sort,
            direction: None,
            document_type: None,
            author: None,
            year_min: None,
            year_max: None,
            tag: tag.map(ToString::to_string),
            collection_id,
            starred: None,
        })
        .await?
        .items;
    let items = if offset == 0 {
        items
    } else {
        service.list_items(Pagination { limit, offset }).await?
    };
    if json_output {
        emit(&items, true)?;
    } else if items.is_empty() {
        println!("No library items found.");
    } else {
        print_items_table(&items);
    }
    Ok(())
}

pub async fn handle_show(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    item_id: i64,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service_readonly(db_path, data_dir, blob_dir)?;
    let item = service
        .get_item(item_id)
        .await?
        .ok_or_else(|| format!("item {item_id} not found"))?;
    let metadata = service.get_item_metadata(item_id).await?;
    if json_output {
        emit(
            &serde_json::json!({"item": item, "metadata": metadata}),
            true,
        )?;
    } else {
        println!("ID:            {}", item.id);
        println!("Title:         {}", item.title);
        println!("Type:          {}", item.document_type);
        println!("Authors:       {}", item.authors.join(", "));
        if let Some(year) = item.year {
            println!("Year:          {}", year);
        }
        if let Some(doi) = &item.doi {
            println!("DOI:           {}", doi);
        }
        if let Some(journal) = &item.journal {
            println!("Journal:       {}", journal);
        }
        if let Some(vol) = &item.volume {
            println!("Volume:        {}", vol);
        }
        if let Some(pages) = &item.pages {
            println!("Pages:         {}", pages);
        }
        if let Some(publisher) = &item.publisher {
            println!("Publisher:     {}", publisher);
        }
        if let Some(abstract_text) = &item.abstract_text {
            println!("Abstract:      {}", abstract_text);
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn handle_update(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    item_id: i64,
    title: Option<String>,
    document_type: Option<String>,
    year: Option<i32>,
    doi: Option<String>,
    journal: Option<String>,
    abstract_text: Option<String>,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    let current = service
        .get_item(item_id)
        .await?
        .ok_or_else(|| format!("item {item_id} not found"))?;
    let item = service
        .update_item_versioned(
            item_id,
            LibraryItemInput {
                sha256: current.sha256,
                document_type: document_type.or(Some(current.document_type)),
                title: title.unwrap_or(current.title),
                authors: current.authors,
                year: year.or(current.year),
                doi: doi.or(current.doi),
                isbn: current.isbn,
                arxiv_id: current.arxiv_id,
                pmid: current.pmid,
                pmcid: current.pmcid,
                abstract_text: abstract_text.or(current.abstract_text),
                journal: journal.or(current.journal),
                volume: current.volume,
                issue: current.issue,
                pages: current.pages,
                publisher: current.publisher,
                url: current.url,
                starred: Some(current.starred),
                tags: Some(current.tags),
                expected_version: Some(current.version),
            },
            Some(current.version),
        )
        .await?;
    if json_output {
        emit(&item, true)?;
    } else {
        println!("Updated item #{}.", item.id);
    }
    Ok(())
}

pub async fn handle_delete(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    item_id: i64,
    confirmed: bool,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if !confirmed {
        return Err("deleting an item requires --yes".into());
    }
    let service = open_service(db_path, data_dir, blob_dir)?;
    if !service.delete_item(item_id).await? {
        return Err(format!("item {item_id} not found").into());
    }
    emit(&serde_json::json!({"deleted_id": item_id}), json_output)
}

pub async fn handle_import(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    file: &Path,
    format: Option<&str>,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let content = fs::read(file)?;
    let format = format
        .map(ToString::to_string)
        .or_else(|| {
            file.extension()
                .and_then(|v| v.to_str())
                .map(ToString::to_string)
        })
        .unwrap_or_else(|| "auto".to_string());
    let service = open_service(db_path, data_dir, blob_dir)?;
    let result = service
        .import_content(ImportContentRequest {
            format,
            content,
            source_path: Some(file.to_string_lossy().into_owned()),
        })
        .await?;
    if json_output {
        emit(&result, true)?;
    } else {
        println!("Imported {} item(s).", result.imported_count);
        for error in result.errors {
            eprintln!("error: {error}");
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub enum CliFormat {
    Bibtex,
    ZoteroBibtex,
    Ris,
    CslJson,
}

#[allow(clippy::too_many_arguments)]
pub async fn handle_export(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    item_id: Option<i64>,
    all: bool,
    format: CliFormat,
    output: Option<&Path>,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    let ids = if all {
        service
            .list_items(Pagination {
                limit: 100_000,
                offset: 0,
            })
            .await?
            .into_iter()
            .map(|item| item.id)
            .collect()
    } else if let Some(id) = item_id {
        vec![id]
    } else {
        return Err("provide an item ID or --all".into());
    };
    let format_name = match format {
        CliFormat::Bibtex => "bibtex",
        CliFormat::ZoteroBibtex => "zotero-bibtex",
        CliFormat::Ris => "ris",
        CliFormat::CslJson => "csl-json",
    };
    let result = service
        .export_items(ExportRequest {
            format: format_name.to_string(),
            item_ids: ids,
        })
        .await?;
    if !json_output {
        for warning in &result.warnings {
            eprintln!("warning: {warning}");
        }
    }
    if let Some(path) = output {
        fs::write(path, &result.content)?;
    } else if json_output {
        emit(&result, true)?;
    } else {
        print!("{}", result.content);
    }
    Ok(())
}

pub async fn handle_backup_create(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    output: &Path,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    let database = service.db();
    let database = database.lock().await;
    let manifest = backup::write_archive(database.conn(), blob_dir, output)?;
    if json_output {
        emit(&manifest, true)?;
    } else {
        println!("Created backup at {}.", output.display());
        println!("Included {} archive file(s).", manifest.files.len());
    }
    Ok(())
}

pub fn handle_backup_restore(
    archive_path: &Path,
    db_path: &Path,
    blob_dir: &Path,
    lock_path: &Path,
    confirmed: bool,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let manifest = backup::restore_archive(archive_path, db_path, blob_dir, lock_path, confirmed)?;
    if json_output {
        emit(&manifest, true)?;
    } else {
        println!("Restored backup into {}.", db_path.display());
        println!("Restored {} archive file(s).", manifest.files.len());
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub enum CliStyle {
    Abnt,
    Apa,
    Mla,
    Chicago,
}

pub async fn handle_cite(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    item_id: i64,
    style: CliStyle,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let style = match style {
        CliStyle::Abnt => "abnt",
        CliStyle::Apa => "apa",
        CliStyle::Mla => "mla",
        CliStyle::Chicago => "chicago",
    };
    let service = open_service(db_path, data_dir, blob_dir)?;
    let result = service
        .cite_item(nib_app::CiteRequest {
            item_id,
            style: style.to_string(),
        })
        .await?;
    if json_output {
        emit(&result, true)?;
    } else {
        println!("{}", result.citation);
    }
    Ok(())
}

pub async fn handle_enrich_all(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    provider: Option<String>,
    _verbose: u8,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    let provider_name = provider.unwrap_or_else(|| "auto".to_string());

    let pb = if !json_output {
        let bar = ProgressBar::new_spinner();
        bar.set_style(
            ProgressStyle::default_spinner()
                .tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏")
                .template("{spinner:.green} [{elapsed_precise}] {msg}")
                .unwrap_or_else(|_| ProgressStyle::default_spinner()),
        );
        bar.enable_steady_tick(std::time::Duration::from_millis(80));
        bar.set_message(format!(
            "Enriching all library items (provider: {})...",
            provider_name
        ));
        Some(bar)
    } else {
        None
    };

    let stats = service.enrich_all(Some(&provider_name)).await?;

    if let Some(bar) = pb {
        bar.finish_and_clear();
    }

    if json_output {
        emit(&stats, true)?;
    } else {
        println!("Enrichment complete (provider: {}):", provider_name);
        println!("  Total items:     {}", stats.total_items);
        println!("  Enriched items:  {}", stats.enriched_items);
        println!("  Unchanged items: {}", stats.unchanged_items);
        println!("  Failed items:    {}", stats.failed_items);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn handle_enrich(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    item_id: i64,
    provider: String,
    preview_only: bool,
    fields: Option<String>,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    let preview = service
        .preview_enrichment(EnrichmentPreviewRequest {
            item_id,
            provider: (provider != "auto").then_some(provider),
        })
        .await?;
    if preview_only || fields.is_none() {
        if json_output {
            emit(&preview, true)?;
        } else {
            println!("Enrichment preview for item #{item_id}");
            for field in preview
                .report
                .as_ref()
                .map(|report| &report.fields)
                .into_iter()
                .flatten()
            {
                println!("{}: {}", field.field, field.action);
            }
        }
        return Ok(());
    }
    let fields = fields
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|field| !field.is_empty())
        .map(ToString::to_string)
        .collect();
    let result = service
        .apply_enrichment(EnrichmentApplyRequest {
            item_id,
            run_id: preview
                .report
                .as_ref()
                .map(|report| report.run_id)
                .unwrap_or(0),
            fields,
            expected_version: preview.item.as_ref().map(|item| item.version),
            force_locked: false,
        })
        .await?;
    if json_output {
        emit(&result, true)?;
    } else {
        println!(
            "Applied {} field(s) to item #{}.",
            result.applied_fields.len(),
            item_id
        );
    }
    Ok(())
}

pub async fn handle_chunk_status(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    status: Option<String>,
    limit: usize,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    let result = service
        .list_processing_states(status.as_deref(), limit)
        .await?;
    if json_output {
        emit(&result, true)?;
    } else {
        for state in result {
            println!(
                "{}: {} / {}",
                state.item_id, state.metadata_status, state.chunk_status
            );
        }
    }
    Ok(())
}

pub async fn handle_chunk_run(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    target: &str,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    let ids: Vec<i64> = if target == "all" {
        service
            .list_processing_states(Some("pending"), 100_000)
            .await?
            .into_iter()
            .map(|state| state.item_id)
            .collect()
    } else {
        vec![target.parse()?]
    };
    let mut results = Vec::new();
    for id in ids {
        results.push(service.chunk_item(id).await?);
    }
    if json_output {
        emit(&results, true)?;
    } else {
        println!("Chunked {} item(s).", results.len());
    }
    Ok(())
}

pub async fn handle_collection_list(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    let result = service.list_collections().await?;
    if json_output {
        emit(&result, true)?;
    } else if result.is_empty() {
        println!("No collections found.");
    } else {
        println!("{:<6} {:<24} {}", "ID", "NAME", "DESCRIPTION");
        for collection in result {
            println!(
                "{:<6} {:<24} {}",
                collection.id,
                collection.name,
                collection.description.as_deref().unwrap_or("")
            );
        }
    }
    Ok(())
}

pub async fn handle_collection_create(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    name: String,
    description: Option<String>,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    let result = service
        .create_collection(CollectionInput {
            name,
            description,
            parent_id: None,
        })
        .await?;
    emit(&result, json_output)
}

pub async fn handle_collection_delete(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    id: i64,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    if !service.delete_collection(id).await? {
        return Err(format!("collection {id} not found").into());
    }
    emit(&serde_json::json!({"deleted_id": id}), json_output)
}

pub async fn handle_collection_link(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    item_id: i64,
    collection_id: i64,
    add: bool,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    if add {
        service
            .add_item_to_collection(item_id, collection_id)
            .await?;
    } else {
        service
            .remove_item_from_collection(item_id, collection_id)
            .await?;
    }
    emit(
        &serde_json::json!({"status": if add {"added"} else {"removed"}, "item_id": item_id, "collection_id": collection_id}),
        json_output,
    )
}

pub async fn handle_tag(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    action: TagAction,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    match action {
        TagAction::List => {
            let tags = service.list_tags().await?;
            if json_output {
                emit(&tags, true)?;
            } else if tags.is_empty() {
                println!("No tags found.");
            } else {
                println!("{:<6} {}", "ID", "NAME");
                for tag in tags {
                    println!("{:<6} {}", tag.id, tag.name);
                }
            }
        }
        TagAction::Create(name) => {
            let tag = service.create_tag(&name).await?;
            emit(&tag, json_output)?;
        }
        TagAction::Delete(id) => {
            if !service.delete_tag(id).await? {
                return Err(format!("tag {id} not found").into());
            }
            emit(&serde_json::json!({"deleted_id": id}), json_output)?;
        }
        TagAction::Link {
            item_id,
            tag_id,
            add,
        } => {
            if add {
                service.add_tag_to_item(item_id, tag_id).await?;
            } else {
                service.remove_tag_from_item(item_id, tag_id).await?;
            }
            emit(
                &serde_json::json!({"status": if add {"added"} else {"removed"}, "item_id": item_id, "tag_id": tag_id}),
                json_output,
            )?;
        }
    };
    Ok(())
}

pub enum TagAction {
    List,
    Create(String),
    Delete(i64),
    Link {
        item_id: i64,
        tag_id: i64,
        add: bool,
    },
}

pub async fn handle_note(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    action: NoteAction,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    let result = match action {
        NoteAction::List(item_id) => {
            serde_json::to_value(service.list_notes_for_item(item_id).await?)?
        }
        NoteAction::Create { item_id, content } => {
            serde_json::to_value(service.create_note(NoteInput { item_id, content }).await?)?
        }
        NoteAction::Get(id) => serde_json::to_value(
            service
                .get_note(id)
                .await?
                .ok_or_else(|| format!("note {id} not found"))?,
        )?,
        NoteAction::Update { id, content } => {
            serde_json::to_value(service.update_note(id, &content).await?)?
        }
        NoteAction::Delete(id) => {
            if !service.delete_note(id).await? {
                return Err(format!("note {id} not found").into());
            }
            serde_json::json!({"deleted_id": id})
        }
    };
    emit(&result, json_output)
}

pub enum NoteAction {
    List(i64),
    Create { item_id: i64, content: String },
    Get(i64),
    Update { id: i64, content: String },
    Delete(i64),
}

pub async fn handle_jobs(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    action: JobAction,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    match action {
        JobAction::List => {
            let jobs = service.list_jobs().await?;
            if json_output {
                emit(&jobs, true)?;
            } else if jobs.is_empty() {
                println!("No background jobs found.");
            } else {
                println!(
                    "{:<6} {:<10} {:<18} {:<10} {:<10} {}",
                    "ID", "STATUS", "KIND", "ATTEMPTS", "ITEM_ID", "UPDATED"
                );
                for job in jobs {
                    let item_id = job
                        .item_id
                        .map(|id| id.to_string())
                        .unwrap_or_else(|| "-".to_string());
                    println!(
                        "{:<6} {:<10} {:<18} {:<10} {:<10} {}",
                        job.id, job.status, job.kind, job.attempts, item_id, job.updated_at
                    );
                }
            }
        }
        JobAction::Get(id) => {
            let job = service
                .get_job(id)
                .await?
                .ok_or_else(|| format!("job {id} not found"))?;
            emit(&job, json_output)?;
        }
        JobAction::Retry(id) => {
            let job = service.retry_job(id).await?;
            emit(&job, json_output)?;
        }
    };
    Ok(())
}

pub enum JobAction {
    List,
    Get(i64),
    Retry(i64),
}

pub async fn handle_dedup(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    action: DedupAction,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    let result = match action {
        DedupAction::Find => serde_json::to_value(service.find_duplicates().await?)?,
        DedupAction::Preview(limit) => {
            serde_json::to_value(service.preview_duplicate_reviews(limit).await?)?
        }
        DedupAction::Get(id) => serde_json::to_value(
            service
                .get_duplicate_review(id)
                .await?
                .ok_or_else(|| format!("review {id} not found"))?,
        )?,
        DedupAction::Resolve {
            review_id,
            decision,
            confirm,
            left_version,
            right_version,
        } => serde_json::to_value(
            service
                .resolve_duplicate_review(DuplicateResolutionRequest {
                    review_id,
                    decision,
                    confirm,
                    expected_left_version: left_version,
                    expected_right_version: right_version,
                })
                .await?,
        )?,
        DedupAction::Merge {
            primary_id,
            duplicate_id,
            confirm,
        } => {
            if !confirm {
                return Err("merging items requires --yes".into());
            }
            serde_json::to_value(service.merge_items(primary_id, duplicate_id).await?)?
        }
    };
    emit(&result, json_output)
}

pub enum DedupAction {
    Find,
    Preview(usize),
    Get(i64),
    Resolve {
        review_id: i64,
        decision: String,
        confirm: bool,
        left_version: i64,
        right_version: i64,
    },
    Merge {
        primary_id: i64,
        duplicate_id: i64,
        confirm: bool,
    },
}

pub async fn handle_rename(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    action: RenameAction,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    let result = match action {
        RenameAction::Preview { item_id, limit } => serde_json::to_value(
            service
                .preview_filename_proposals(FilenameProposalPreviewRequest {
                    item_ids: item_id.into_iter().collect(),
                    scope: None,
                    limit,
                })
                .await?,
        )?,
        RenameAction::Apply {
            proposal_ids,
            confirm,
        } => serde_json::to_value(
            service
                .apply_filename_proposals(FilenameProposalApplyRequest {
                    proposal_ids,
                    confirm,
                })
                .await?,
        )?,
    };
    emit(&result, json_output)
}

pub enum RenameAction {
    Preview {
        item_id: Option<i64>,
        limit: usize,
    },
    Apply {
        proposal_ids: Vec<i64>,
        confirm: bool,
    },
}

pub async fn handle_blob_gc(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    apply: bool,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    let result = service.blob_gc(apply).await?;
    emit(&result, json_output)
}

pub async fn handle_purge(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    confirm: bool,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if !confirm {
        return Err("purging the library requires --confirm or --yes".into());
    }
    let service = open_service(db_path, data_dir, blob_dir)?;
    let result = service.purge(true).await?;
    emit(&result, json_output)
}

pub async fn handle_metadata_update(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    item_id: i64,
    metadata: CanonicalMetadata,
    expected_version: Option<i64>,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    service
        .update_item_metadata(item_id, &metadata, expected_version)
        .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn handle_annotation(
    db_path: &Path,
    data_dir: &Path,
    blob_dir: &Path,
    item_id: i64,
    page: Option<i64>,
    highlight: Option<String>,
    comment: Option<String>,
    bbox_json: Option<String>,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = open_service(db_path, data_dir, blob_dir)?;
    let result = service
        .create_annotation(AnnotationInput {
            item_id,
            page,
            highlight,
            comment,
            bbox_json,
        })
        .await?;
    emit(&result, json_output)
}
