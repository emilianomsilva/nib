#![allow(clippy::print_literal)]

pub mod commands;
pub mod mcp;
pub mod server;

use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "nib",
    version,
    about = "Nib — headless, local-first academic reference manager",
    after_help = "EXAMPLES:\n  \
      nib index /path/to/papers/                 Index directory with fast extraction\n  \
      nib search \"gold leaching\" --tag mining     Deterministic FTS5 BM25 search\n  \
      nib list                                   List documents in tabular format\n  \
      nib show 1                                 Show full document details\n  \
      nib cite 1 --style apa                     Format citation (apa, mla, chicago, abnt)\n  \
      nib export 1 --format zotero-bibtex        Export Zotero BibTeX with linked files\n  \
      nib enrich 1 --preview                     Preview automated metadata enrichment\n  \
      nib serve --open                           Launch REST API & embedded UI in browser\n  \
      nib mcp                                    Run Stdio MCP server for Claude/LLMs"
)]
struct Cli {
    #[arg(
        short = 'd',
        long,
        global = true,
        env = "NIB_DB",
        help = "Custom SQLite database file path"
    )]
    db: Option<PathBuf>,
    #[arg(
        long,
        global = true,
        env = "NIB_DATA_DIR",
        help = "Custom Nib data directory"
    )]
    data_dir: Option<PathBuf>,
    #[arg(
        long,
        global = true,
        help = "Output stable machine-readable JSON to stdout"
    )]
    json: bool,
    #[arg(
        short = 'v',
        long,
        global = true,
        action = clap::ArgAction::Count,
        help = "Increase verbosity level (-v for verbose, -vv for debug/trace)"
    )]
    verbose: u8,
    #[arg(
        long,
        global = true,
        default_value = "text",
        help = "Log format (text or json)"
    )]
    log_format: String,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    #[command(
        alias = "server",
        alias = "ui",
        alias = "web",
        about = "Start HTTP REST API server (port 8095) and embedded Web UI",
        after_help = "EXAMPLES:\n  nib serve\n  nib serve --port 9000\n  nib serve --open"
    )]
    Serve {
        #[arg(
            short,
            long,
            default_value_t = 8095,
            env = "NIB_HTTP_PORT",
            help = "HTTP server port"
        )]
        port: u16,
        #[arg(
            long,
            default_value = "127.0.0.1",
            env = "NIB_HTTP_HOST",
            help = "HTTP listen address"
        )]
        host: String,
        #[arg(long, help = "Open the Nib web application in the default web browser")]
        open: bool,
    },
    #[command(
        about = "Run or configure Stdio MCP 2.0 JSON-RPC server for LLM integration",
        after_help = "EXAMPLES:\n  nib mcp\n  nib mcp print\n  nib mcp install --client claude-desktop"
    )]
    Mcp {
        #[command(subcommand)]
        subcommand: Option<McpSubcommands>,
        #[arg(long)]
        client: Option<String>,
        #[arg(long, default_value = "nib")]
        name: String,
        #[arg(long)]
        command: Option<String>,
        #[arg(long)]
        config: Option<String>,
        #[arg(long)]
        dry_run: bool,
    },
    #[command(
        alias = "add",
        about = "Index documents or directories with fast extraction, hashing, and FTS5 search",
        after_help = "EXAMPLES:\n  nib index /path/to/papers/\n  nib -v index /path/to/papers/ --no-enrich\n  nib index /path/to/papers/ --metadata-only\n  nib index paper.pdf --copy"
    )]
    Index {
        #[arg(default_value = ".", help = "Files or directories to scan and index")]
        paths: Vec<PathBuf>,
        #[arg(
            long,
            help = "Skip automated online metadata enrichment during indexing"
        )]
        no_enrich: bool,
        #[arg(
            long,
            alias = "no-chunk",
            help = "Extract and store metadata only without fulltext chunking"
        )]
        metadata_only: bool,
        #[arg(
            short,
            long,
            help = "Force re-indexing of previously indexed documents"
        )]
        force: bool,
        #[arg(long, default_value_t = 500, help = "Database transaction batch size")]
        batch_size: usize,
        #[arg(long, help = "Extraction concurrency limit")]
        concurrency: Option<usize>,
        #[arg(
            long,
            help = "Copy source files into content-addressed blob storage (default: keep files in place)"
        )]
        copy: bool,
    },
    #[command(
        about = "Analyze document metadata without generating fulltext chunks immediately",
        after_help = "EXAMPLES:\n  nib analyze paper.pdf\n  nib analyze /path/to/papers/"
    )]
    Analyze {
        #[arg(default_value = ".", help = "Files or directories to analyze")]
        paths: Vec<PathBuf>,
        #[arg(long, help = "Skip automated metadata enrichment")]
        no_enrich: bool,
        #[arg(
            long,
            help = "Copy source files into content-addressed blob storage (default: keep files in place)"
        )]
        copy: bool,
    },
    #[command(
        about = "Chunk analyzed documents or manage background chunking queue",
        after_help = "EXAMPLES:\n  nib chunk --all\n  nib chunk 42\n  nib chunk status"
    )]
    Chunk {
        target: Option<String>,
        #[arg(long, help = "Chunk all pending analyzed items")]
        all: bool,
        #[arg(long, help = "Retry failed chunking jobs")]
        retry: bool,
        #[command(subcommand)]
        subcommand: Option<ChunkSubcommands>,
    },
    #[command(
        alias = "query",
        alias = "s",
        about = "Deterministic FTS5 BM25 full-text search across items and chunks",
        after_help = "EXAMPLES:\n  nib search \"quantum computing\"\n  nib search \"gold leaching\" --tag mining --limit 10\n  nib search \"catalysis\" --scope chunks"
    )]
    Search {
        #[arg(help = "Search terms / BM25 query expression")]
        query: String,
        #[arg(short, long, value_enum, default_value_t = CliScope::Both, help = "Search scope: items, chunks, or both")]
        scope: CliScope,
        #[arg(
            short,
            long,
            default_value_t = 20,
            help = "Maximum search results to return"
        )]
        limit: usize,
        #[arg(long, default_value_t = 0, help = "Search results pagination offset")]
        offset: usize,
        #[arg(long, help = "Filter results by tag name")]
        tag: Option<String>,
        #[arg(long, help = "Filter results by collection name")]
        collection: Option<String>,
        #[arg(long = "type", help = "Filter results by document type")]
        doc_type: Option<String>,
        #[arg(long, help = "Filter results to starred items only")]
        starred: bool,
    },
    #[command(
        alias = "ls",
        alias = "l",
        about = "List library items with tabular formatting and filters",
        after_help = "EXAMPLES:\n  nib list\n  nib list --all\n  nib list --after 50\n  nib list --tag metallurgy --limit 25\n  nib list --sort year --limit 50"
    )]
    List {
        #[arg(short, long, default_value_t = 50, help = "Maximum items to list")]
        limit: usize,
        #[arg(long, default_value_t = 0, help = "Pagination offset")]
        offset: usize,
        #[arg(
            long,
            help = "Keyset pagination cursor: show items with ID greater than this ID"
        )]
        after: Option<i64>,
        #[arg(long, help = "Stream and display all library items across all pages")]
        all: bool,
        #[arg(long, help = "Filter by tag name")]
        tag: Option<String>,
        #[arg(long, help = "Filter by collection name")]
        collection: Option<String>,
        #[arg(long, help = "Sort field: updated_at, created_at, year, title")]
        sort: Option<String>,
    },
    #[command(
        alias = "metadata",
        alias = "get",
        alias = "info",
        about = "Show detailed metadata and attributes of a library item",
        after_help = "EXAMPLES:\n  nib show 1\n  nib show 1 --json"
    )]
    Show {
        #[arg(help = "Library item ID")]
        item_id: i64,
    },
    #[command(
        about = "Update library item metadata fields",
        after_help = "EXAMPLES:\n  nib update 1 --title \"New Title\" --year 2026\n  nib update 1 --doi \"10.1016/j.biortech.2026.134840\""
    )]
    Update {
        #[arg(help = "Library item ID")]
        item_id: i64,
        #[arg(long, help = "New item title")]
        title: Option<String>,
        #[arg(long = "type", help = "New document type")]
        doc_type: Option<String>,
        #[arg(long, help = "Publication year")]
        year: Option<i32>,
        #[arg(long, help = "Digital Object Identifier (DOI)")]
        doi: Option<String>,
        #[arg(long, help = "Journal name")]
        journal: Option<String>,
        #[arg(long = "abstract", help = "Item abstract text")]
        abstract_text: Option<String>,
    },
    #[command(
        alias = "rm",
        about = "Delete library item from database",
        after_help = "EXAMPLES:\n  nib delete 1 --yes"
    )]
    Delete {
        #[arg(help = "Library item ID")]
        item_id: i64,
        #[arg(long, short = 'y', help = "Confirm permanent deletion")]
        yes: bool,
    },
    #[command(
        about = "Import references from BibTeX, RIS, or CSL-JSON files",
        after_help = "EXAMPLES:\n  nib import references.bib\n  nib import references.ris --format ris"
    )]
    Import {
        #[arg(help = "File to import")]
        file: PathBuf,
        #[arg(short, long, help = "Format: bibtex, ris, csljson (default: auto)")]
        format: Option<String>,
    },
    #[command(
        about = "Export library items to BibTeX, Zotero BibTeX, RIS, or CSL-JSON",
        after_help = "EXAMPLES:\n  nib export 1 --format bibtex\n  nib export --all --format zotero-bibtex > library.bib\n  nib export 1 --format csljson"
    )]
    Export {
        #[arg(help = "Library item ID to export")]
        item_id: Option<i64>,
        #[arg(short, long, value_enum, default_value_t = CliFormat::Bibtex, help = "Export format")]
        format: CliFormat,
        #[arg(long, help = "Export all items in the library")]
        all: bool,
        #[arg(short, long, help = "Write output to file path instead of stdout")]
        out: Option<PathBuf>,
    },
    #[command(
        about = "Create or restore a complete Nib library archive",
        after_help = "EXAMPLES:\n  nib backup create library.nib\n  nib backup restore library.nib --yes"
    )]
    Backup {
        #[command(subcommand)]
        subcommand: BackupSubcommands,
    },
    #[command(
        about = "Format academic citation in APA, MLA, Chicago, or ABNT styles",
        after_help = "EXAMPLES:\n  nib cite 1 --style apa\n  nib cite 1 --style mla\n  nib cite 1 --style chicago\n  nib cite 1 --style abnt"
    )]
    Cite {
        #[arg(help = "Library item ID")]
        item_id: i64,
        #[arg(short, long, value_enum, default_value_t = CliStyle::Apa, help = "Citation style: apa, mla, chicago, abnt")]
        style: CliStyle,
    },
    #[command(
        alias = "re-enrich",
        about = "Automated metadata enrichment across 7 academic providers",
        after_help = "EXAMPLES:\n  \
          nib enrich 1 --preview\n  \
          nib enrich 1 --apply authors,year,publisher\n  \
          nib enrich 1 --provider openalex --preview\n  \
          nib enrich --all\n  \
          nib enrich --all --provider crossref\n  \
          nib enrich --all openalex"
    )]
    Enrich {
        #[arg(help = "Library item ID (e.g. 1) or provider name when using --all (e.g. openalex)")]
        target: Option<String>,
        #[arg(long, help = "Enrich all library items in the database")]
        all: bool,
        #[arg(
            long,
            short = 'p',
            default_value = "auto",
            help = "Provider: auto, openalex, crossref, pubmed, semantic_scholar, dblp, google_books, open_library"
        )]
        provider: String,
        #[arg(
            long,
            help = "Preview enriched metadata differences without modifying the item"
        )]
        preview: bool,
        #[arg(
            long,
            help = "Comma-separated list of field names to apply (e.g. authors,year,abstract_text)"
        )]
        apply: Option<String>,
    },
    #[command(
        about = "Manage collections (list, create, delete, add-item, remove-item)",
        after_help = "EXAMPLES:\n  nib collection list\n  nib collection create --name \"Gold Metallurgy\"\n  nib collection add-item --collection-id 1 --item-id 42"
    )]
    Collection {
        #[command(subcommand)]
        subcommand: CollectionSubcommands,
    },
    #[command(
        about = "Manage tags (list, create, delete, add, remove)",
        after_help = "EXAMPLES:\n  nib tag list\n  nib tag create metallurgy\n  nib tag add 42 1"
    )]
    Tag {
        #[command(subcommand)]
        subcommand: TagSubcommands,
    },
    #[command(
        about = "Manage research notes attached to library items",
        after_help = "EXAMPLES:\n  nib note list --item-id 1\n  nib note create --item-id 1 --content \"Interesting findings on page 4\""
    )]
    Note {
        #[command(subcommand)]
        subcommand: NoteSubcommands,
    },
    #[command(
        about = "Manage durable background jobs (list, get, retry)",
        after_help = "EXAMPLES:\n  nib job list\n  nib job get 1\n  nib job retry 1"
    )]
    Job {
        #[command(subcommand)]
        subcommand: JobSubcommands,
    },
    #[command(
        about = "Detect and resolve duplicate documents in the library",
        after_help = "EXAMPLES:\n  nib dedup --dry-run\n  nib dedup --primary-id 1 --duplicate-id 2 --yes"
    )]
    Dedup {
        #[command(subcommand)]
        subcommand: Option<DedupSubcommands>,
        #[arg(long, help = "Preview merge without writing changes")]
        dry_run: bool,
        #[arg(long, help = "Canonical survivor item ID")]
        primary_id: Option<i64>,
        #[arg(long, help = "Redundant item ID to merge into primary")]
        duplicate_id: Option<i64>,
        #[arg(long, short = 'y', help = "Confirm duplicate item merge")]
        yes: bool,
    },
    #[command(
        about = "Preview or apply safe external filename proposals",
        after_help = "EXAMPLES:\n  nib rename preview\n  nib rename apply --proposal-id 1 --yes"
    )]
    Rename {
        #[command(subcommand)]
        subcommand: RenameSubcommands,
    },
    #[command(
        name = "blob-gc",
        about = "Audit and clean up unreferenced content-addressed blobs",
        after_help = "EXAMPLES:\n  nib blob-gc\n  nib blob-gc --apply"
    )]
    BlobGc {
        #[arg(long, help = "Apply garbage collection to delete orphaned blobs")]
        apply: bool,
    },
    #[command(
        about = "Permanently erase all library items, metadata, and blobs",
        after_help = "EXAMPLES:\n  nib purge --confirm --yes"
    )]
    Purge {
        #[arg(long, short = 'y', help = "Confirm purge operation")]
        confirm: bool,
        #[arg(long, help = "Confirm purge operation")]
        yes: bool,
    },
    #[command(
        alias = "path",
        about = "Print configured data, database, cache, and blob storage paths"
    )]
    Paths,
    #[command(
        alias = "settings",
        about = "Show system health, database status, and provider connectivity"
    )]
    Status,
    #[command(
        about = "Show comprehensive library and database statistics",
        after_help = "EXAMPLES:\n  nib stats\n  nib stats --json"
    )]
    Stats,
}

#[derive(Subcommand)]
enum McpSubcommands {
    Print,
    Install { client: Option<String> },
    All,
}

#[derive(Subcommand)]
enum BackupSubcommands {
    Create {
        #[arg(help = "Output archive path")]
        output: PathBuf,
    },
    Restore {
        #[arg(help = "Input archive path")]
        archive: PathBuf,
        #[arg(
            long,
            short = 'y',
            help = "Confirm replacing the current database and managed files"
        )]
        yes: bool,
    },
}

#[derive(Subcommand)]
enum ChunkSubcommands {
    Status {
        #[arg(long)]
        status: Option<String>,
        #[arg(long, default_value_t = 100)]
        limit: usize,
    },
    Run {
        target: String,
    },
    Retry {
        item_id: i64,
    },
}

#[derive(Subcommand)]
enum CollectionSubcommands {
    List,
    Create {
        #[arg(short, long)]
        name: String,
        #[arg(short, long)]
        description: Option<String>,
    },
    Delete {
        id: i64,
    },
    #[command(name = "add-item")]
    AddItem {
        #[arg(long)]
        collection_id: i64,
        #[arg(long)]
        item_id: i64,
    },
    #[command(name = "remove-item")]
    RemoveItem {
        #[arg(long)]
        collection_id: i64,
        #[arg(long)]
        item_id: i64,
    },
}

#[derive(Subcommand)]
enum TagSubcommands {
    List,
    Create { name: String },
    Delete { id: i64 },
    Add { item_id: i64, tag_id: i64 },
    Remove { item_id: i64, tag_id: i64 },
}

#[derive(Subcommand)]
enum NoteSubcommands {
    List {
        #[arg(long)]
        item_id: Option<i64>,
    },
    Create {
        #[arg(long)]
        item_id: i64,
        #[arg(long)]
        content: String,
    },
    Get {
        id: i64,
    },
    Update {
        #[arg(long)]
        id: i64,
        #[arg(long)]
        content: String,
    },
    Delete {
        id: i64,
    },
}

#[derive(Subcommand)]
enum JobSubcommands {
    List,
    Show { id: i64 },
    Retry { id: i64 },
}

#[derive(Subcommand)]
enum DedupSubcommands {
    Review {
        #[arg(long, default_value_t = 100)]
        limit: usize,
    },
    Show {
        review_id: i64,
    },
    Resolve {
        review_id: i64,
        #[arg(long)]
        decision: Option<String>,
        #[arg(long)]
        keep: Option<String>,
        #[arg(long)]
        left_version: Option<i64>,
        #[arg(long)]
        right_version: Option<i64>,
        #[arg(long, short = 'y')]
        yes: bool,
    },
}

#[derive(Subcommand)]
enum RenameSubcommands {
    Preview {
        #[arg(long)]
        item_id: Option<i64>,
        #[arg(long, default_value_t = 100)]
        limit: usize,
    },
    Apply {
        #[arg(long)]
        proposal_id: String,
        #[arg(long, short = 'y')]
        yes: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum CliScope {
    Items,
    Chunks,
    Both,
}

#[derive(Clone, Copy, ValueEnum)]
enum CliFormat {
    Bibtex,
    ZoteroBibtex,
    Ris,
    Csljson,
}

#[derive(Clone, Copy, ValueEnum)]
enum CliStyle {
    Abnt,
    Apa,
    Mla,
    Chicago,
}

struct AppPaths {
    data_dir: PathBuf,
    db_path: PathBuf,
    lock_path: PathBuf,
    blob_dir: PathBuf,
}

fn resolve_paths(custom_db: Option<PathBuf>, custom_data_dir: Option<PathBuf>) -> AppPaths {
    let data_dir = custom_data_dir
        .or_else(|| std::env::var_os("NIB_DATA_DIR").map(PathBuf::from))
        .or_else(|| dirs::data_local_dir().map(|path| path.join("nib")))
        .unwrap_or_else(|| PathBuf::from(".nib_data"));
    let db_path = custom_db
        .or_else(|| std::env::var_os("NIB_DB").map(PathBuf::from))
        .unwrap_or_else(|| data_dir.join("nib.db"));
    let blob_dir = data_dir.join("attachments");
    let _ = std::fs::create_dir_all(&data_dir);
    let _ = std::fs::create_dir_all(&blob_dir);
    if let Some(parent) = db_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    AppPaths {
        lock_path: data_dir.join("nib.lock"),
        data_dir,
        db_path,
        blob_dir,
    }
}

fn scope(scope: CliScope) -> commands::CliScope {
    match scope {
        CliScope::Items => commands::CliScope::Items,
        CliScope::Chunks => commands::CliScope::Chunks,
        CliScope::Both => commands::CliScope::Both,
    }
}

fn format(format: CliFormat) -> commands::CliFormat {
    match format {
        CliFormat::Bibtex => commands::CliFormat::Bibtex,
        CliFormat::ZoteroBibtex => commands::CliFormat::ZoteroBibtex,
        CliFormat::Ris => commands::CliFormat::Ris,
        CliFormat::Csljson => commands::CliFormat::CslJson,
    }
}

fn style(style: CliStyle) -> commands::CliStyle {
    match style {
        CliStyle::Abnt => commands::CliStyle::Abnt,
        CliStyle::Apa => commands::CliStyle::Apa,
        CliStyle::Mla => commands::CliStyle::Mla,
        CliStyle::Chicago => commands::CliStyle::Chicago,
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    if cli.verbose > 0 {
        let level = match cli.verbose {
            1 => tracing::Level::INFO,
            2 => tracing::Level::DEBUG,
            _ => tracing::Level::TRACE,
        };
        let _ = tracing_subscriber::fmt()
            .with_max_level(level)
            .with_target(false)
            .try_init();
    }
    let _ = cli.log_format;
    let paths = resolve_paths(cli.db, cli.data_dir);
    let json_output = cli.json;
    let verbose = cli.verbose;

    match cli.command {
        Commands::Serve { host, port, open } => {
            server::run_server(server::ServerConfig {
                host,
                port,
                db_path: paths.db_path,
                data_dir: paths.data_dir,
                attachment_dir: paths.blob_dir,
                open_browser: open,
            })
            .await?
        }
        Commands::Mcp {
            subcommand,
            client,
            name,
            command,
            config,
            dry_run,
        } => {
            let command = command.unwrap_or_else(|| {
                std::env::current_exe()
                    .map(|path| path.to_string_lossy().into_owned())
                    .unwrap_or_else(|_| "nib".to_string())
            });
            match subcommand {
                Some(McpSubcommands::Print) => mcp::print_mcp_config(&name, &command, json_output)?,
                Some(McpSubcommands::Install { client: sub_client }) => mcp::install_mcp_client(
                    &sub_client
                        .or(client)
                        .unwrap_or_else(|| "opencode".to_string()),
                    &name,
                    &command,
                    config.as_deref(),
                    dry_run,
                )?,
                Some(McpSubcommands::All) => {
                    mcp::install_all_mcp_clients(&name, &command, config.as_deref(), dry_run)?
                }
                None if client.is_some() => mcp::install_mcp_client(
                    &client.unwrap_or_default(),
                    &name,
                    &command,
                    config.as_deref(),
                    dry_run,
                )?,
                None => {
                    mcp::run_stdio_mcp_server(paths.db_path, paths.data_dir, paths.blob_dir).await?
                }
            }
        }
        Commands::Index {
            paths: targets,
            no_enrich,
            metadata_only,
            force,
            batch_size,
            concurrency,
            copy,
        } => {
            commands::handle_index(
                &paths.db_path,
                &paths.data_dir,
                &paths.blob_dir,
                &targets,
                no_enrich,
                metadata_only,
                force,
                batch_size,
                concurrency,
                !copy,
                verbose,
                json_output,
            )
            .await?
        }
        Commands::Analyze {
            paths: targets,
            no_enrich: _,
            copy,
        } => {
            commands::handle_analyze(
                &paths.db_path,
                &paths.data_dir,
                &paths.blob_dir,
                &targets,
                !copy,
                verbose,
                json_output,
            )
            .await?
        }
        Commands::Chunk {
            target,
            all,
            retry: _,
            subcommand,
        } => match subcommand {
            Some(ChunkSubcommands::Status { status, limit }) => {
                commands::handle_chunk_status(
                    &paths.db_path,
                    &paths.data_dir,
                    &paths.blob_dir,
                    status,
                    limit,
                    json_output,
                )
                .await?
            }
            Some(ChunkSubcommands::Run { target }) => {
                commands::handle_chunk_run(
                    &paths.db_path,
                    &paths.data_dir,
                    &paths.blob_dir,
                    &target,
                    json_output,
                )
                .await?
            }
            Some(ChunkSubcommands::Retry { item_id }) => {
                commands::handle_chunk_run(
                    &paths.db_path,
                    &paths.data_dir,
                    &paths.blob_dir,
                    &item_id.to_string(),
                    json_output,
                )
                .await?
            }
            None => {
                commands::handle_chunk_run(
                    &paths.db_path,
                    &paths.data_dir,
                    &paths.blob_dir,
                    if all {
                        "all"
                    } else {
                        target.as_deref().unwrap_or("all")
                    },
                    json_output,
                )
                .await?
            }
        },
        Commands::Search {
            query,
            scope: search_scope,
            limit,
            offset,
            tag,
            collection,
            doc_type,
            starred,
        } => {
            commands::handle_search(
                &paths.db_path,
                &paths.data_dir,
                &paths.blob_dir,
                &query,
                scope(search_scope),
                limit,
                offset,
                tag.as_deref(),
                collection.as_deref().and_then(|value| value.parse().ok()),
                doc_type,
                starred,
                json_output,
            )
            .await?
        }
        Commands::List {
            limit,
            offset,
            after,
            all,
            tag,
            collection,
            sort,
        } => {
            commands::handle_list(
                &paths.db_path,
                &paths.data_dir,
                &paths.blob_dir,
                limit,
                offset,
                after,
                all,
                tag.as_deref(),
                collection.as_deref().and_then(|value| value.parse().ok()),
                sort,
                json_output,
            )
            .await?
        }
        Commands::Show { item_id } => {
            commands::handle_show(
                &paths.db_path,
                &paths.data_dir,
                &paths.blob_dir,
                item_id,
                json_output,
            )
            .await?
        }
        Commands::Update {
            item_id,
            title,
            doc_type,
            year,
            doi,
            journal,
            abstract_text,
        } => {
            commands::handle_update(
                &paths.db_path,
                &paths.data_dir,
                &paths.blob_dir,
                item_id,
                title,
                doc_type,
                year,
                doi,
                journal,
                abstract_text,
                json_output,
            )
            .await?
        }
        Commands::Delete { item_id, yes } => {
            commands::handle_delete(
                &paths.db_path,
                &paths.data_dir,
                &paths.blob_dir,
                item_id,
                yes,
                json_output,
            )
            .await?
        }
        Commands::Import {
            file,
            format: import_format,
        } => {
            commands::handle_import(
                &paths.db_path,
                &paths.data_dir,
                &paths.blob_dir,
                &file,
                import_format.as_deref(),
                json_output,
            )
            .await?
        }
        Commands::Export {
            item_id,
            format: export_format,
            all,
            out,
        } => {
            commands::handle_export(
                &paths.db_path,
                &paths.data_dir,
                &paths.blob_dir,
                item_id,
                all,
                format(export_format),
                out.as_deref(),
                json_output,
            )
            .await?
        }
        Commands::Backup { subcommand } => match subcommand {
            BackupSubcommands::Create { output } => {
                commands::handle_backup_create(
                    &paths.db_path,
                    &paths.data_dir,
                    &paths.blob_dir,
                    &output,
                    json_output,
                )
                .await?
            }
            BackupSubcommands::Restore { archive, yes } => commands::handle_backup_restore(
                &archive,
                &paths.db_path,
                &paths.blob_dir,
                &paths.lock_path,
                yes,
                json_output,
            )?,
        },
        Commands::Cite {
            item_id,
            style: citation_style,
        } => {
            commands::handle_cite(
                &paths.db_path,
                &paths.data_dir,
                &paths.blob_dir,
                item_id,
                style(citation_style),
                json_output,
            )
            .await?
        }
        Commands::Enrich {
            target,
            all,
            provider,
            preview,
            apply,
        } => {
            let mut is_all = all;
            let mut item_id = None;
            let mut target_provider = if provider != "auto" {
                Some(provider)
            } else {
                None
            };

            if let Some(ref t) = target {
                if let Ok(id) = t.parse::<i64>() {
                    item_id = Some(id);
                } else {
                    target_provider = Some(t.clone());
                    is_all = true;
                }
            }

            if is_all || item_id.is_none() {
                commands::handle_enrich_all(
                    &paths.db_path,
                    &paths.data_dir,
                    &paths.blob_dir,
                    target_provider,
                    verbose,
                    json_output,
                )
                .await?
            } else if let Some(id) = item_id {
                commands::handle_enrich(
                    &paths.db_path,
                    &paths.data_dir,
                    &paths.blob_dir,
                    id,
                    target_provider.unwrap_or_else(|| "auto".to_string()),
                    preview,
                    apply,
                    json_output,
                )
                .await?
            }
        }
        Commands::Collection { subcommand } => match subcommand {
            CollectionSubcommands::List => {
                commands::handle_collection_list(
                    &paths.db_path,
                    &paths.data_dir,
                    &paths.blob_dir,
                    json_output,
                )
                .await?
            }
            CollectionSubcommands::Create { name, description } => {
                commands::handle_collection_create(
                    &paths.db_path,
                    &paths.data_dir,
                    &paths.blob_dir,
                    name,
                    description,
                    json_output,
                )
                .await?
            }
            CollectionSubcommands::Delete { id } => {
                commands::handle_collection_delete(
                    &paths.db_path,
                    &paths.data_dir,
                    &paths.blob_dir,
                    id,
                    json_output,
                )
                .await?
            }
            CollectionSubcommands::AddItem {
                collection_id,
                item_id,
            } => {
                commands::handle_collection_link(
                    &paths.db_path,
                    &paths.data_dir,
                    &paths.blob_dir,
                    item_id,
                    collection_id,
                    true,
                    json_output,
                )
                .await?
            }
            CollectionSubcommands::RemoveItem {
                collection_id,
                item_id,
            } => {
                commands::handle_collection_link(
                    &paths.db_path,
                    &paths.data_dir,
                    &paths.blob_dir,
                    item_id,
                    collection_id,
                    false,
                    json_output,
                )
                .await?
            }
        },
        Commands::Tag { subcommand } => {
            commands::handle_tag(
                &paths.db_path,
                &paths.data_dir,
                &paths.blob_dir,
                match subcommand {
                    TagSubcommands::List => commands::TagAction::List,
                    TagSubcommands::Create { name } => commands::TagAction::Create(name),
                    TagSubcommands::Delete { id } => commands::TagAction::Delete(id),
                    TagSubcommands::Add { item_id, tag_id } => commands::TagAction::Link {
                        item_id,
                        tag_id,
                        add: true,
                    },
                    TagSubcommands::Remove { item_id, tag_id } => commands::TagAction::Link {
                        item_id,
                        tag_id,
                        add: false,
                    },
                },
                json_output,
            )
            .await?
        }
        Commands::Note { subcommand } => {
            let action = match subcommand {
                NoteSubcommands::List { item_id: Some(id) } => commands::NoteAction::List(id),
                NoteSubcommands::List { item_id: None } => {
                    return Err("note list requires --item-id".into())
                }
                NoteSubcommands::Create { item_id, content } => {
                    commands::NoteAction::Create { item_id, content }
                }
                NoteSubcommands::Get { id } => commands::NoteAction::Get(id),
                NoteSubcommands::Update { id, content } => {
                    commands::NoteAction::Update { id, content }
                }
                NoteSubcommands::Delete { id } => commands::NoteAction::Delete(id),
            };
            commands::handle_note(
                &paths.db_path,
                &paths.data_dir,
                &paths.blob_dir,
                action,
                json_output,
            )
            .await?;
        }
        Commands::Job { subcommand } => {
            commands::handle_jobs(
                &paths.db_path,
                &paths.data_dir,
                &paths.blob_dir,
                match subcommand {
                    JobSubcommands::List => commands::JobAction::List,
                    JobSubcommands::Show { id } => commands::JobAction::Get(id),
                    JobSubcommands::Retry { id } => commands::JobAction::Retry(id),
                },
                json_output,
            )
            .await?
        }
        Commands::Dedup {
            subcommand,
            dry_run,
            primary_id,
            duplicate_id,
            yes,
        } => {
            let action = match subcommand {
                Some(DedupSubcommands::Review { limit }) => commands::DedupAction::Preview(limit),
                Some(DedupSubcommands::Show { review_id }) => commands::DedupAction::Get(review_id),
                Some(DedupSubcommands::Resolve {
                    review_id,
                    decision,
                    keep,
                    left_version,
                    right_version,
                    yes: confirmed,
                }) => commands::DedupAction::Resolve {
                    review_id,
                    decision: decision.or(keep).unwrap_or_else(|| "keep_left".to_string()),
                    confirm: confirmed,
                    left_version: left_version.unwrap_or(1),
                    right_version: right_version.unwrap_or(1),
                },
                None if let (Some(primary_id), Some(duplicate_id)) = (primary_id, duplicate_id) => {
                    commands::DedupAction::Merge {
                        primary_id,
                        duplicate_id,
                        confirm: yes && !dry_run,
                    }
                }
                None => commands::DedupAction::Find,
            };
            commands::handle_dedup(
                &paths.db_path,
                &paths.data_dir,
                &paths.blob_dir,
                action,
                json_output,
            )
            .await?;
        }
        Commands::Rename { subcommand } => {
            commands::handle_rename(
                &paths.db_path,
                &paths.data_dir,
                &paths.blob_dir,
                match subcommand {
                    RenameSubcommands::Preview { item_id, limit } => {
                        commands::RenameAction::Preview { item_id, limit }
                    }
                    RenameSubcommands::Apply { proposal_id, yes } => {
                        commands::RenameAction::Apply {
                            proposal_ids: proposal_id
                                .split(',')
                                .filter_map(|value| value.trim().parse().ok())
                                .collect(),
                            confirm: yes,
                        }
                    }
                },
                json_output,
            )
            .await?
        }
        Commands::BlobGc { apply } => {
            commands::handle_blob_gc(
                &paths.db_path,
                &paths.data_dir,
                &paths.blob_dir,
                apply,
                json_output,
            )
            .await?
        }
        Commands::Purge { confirm, yes } => {
            commands::handle_purge(
                &paths.db_path,
                &paths.data_dir,
                &paths.blob_dir,
                confirm || yes,
                json_output,
            )
            .await?
        }
        Commands::Paths => commands::handle_paths(
            &paths.data_dir,
            &paths.db_path,
            &paths.blob_dir,
            json_output,
        ),
        Commands::Status => {
            commands::handle_status(
                &paths.db_path,
                &paths.data_dir,
                &paths.lock_path,
                &paths.blob_dir,
                json_output,
            )
            .await?
        }
        Commands::Stats => {
            commands::handle_stats(
                &paths.db_path,
                &paths.data_dir,
                &paths.blob_dir,
                json_output,
            )
            .await?
        }
    }
    Ok(())
}
