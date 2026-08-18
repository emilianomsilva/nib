use std::fs;

use toth_etl::{extract_bytes, extract_path, DocumentFormat, EtlError, ExtractOptions};

#[test]
fn extraction_is_deterministic_and_section_aware() {
    let input = b"# A Deterministic Paper\n\nDOI: 10.1000/example.1\n\n## Methods\n\nThis is the method text.";
    let first = extract_bytes("paper.md", input, &ExtractOptions::default()).unwrap();
    let second = extract_bytes("paper.md", input, &ExtractOptions::default()).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.source.format, DocumentFormat::Markdown);
    assert_eq!(first.metadata.title, "A Deterministic Paper");
    assert_eq!(first.metadata.doi.as_deref(), Some("10.1000/example.1"));
    assert!(first
        .chunks
        .iter()
        .any(|c| c.section == ["A Deterministic Paper", "Methods"]));
}

#[test]
fn long_unbroken_lines_are_never_over_limit() {
    let input = "x".repeat(10_001);
    let mut options = ExtractOptions::default();
    options.limits.max_chunk_chars = 100;
    let result = extract_bytes("paper.txt", input.as_bytes(), &options).unwrap();
    assert!(result.chunks.iter().all(|c| c.text.chars().count() <= 100));
}

#[test]
fn invalid_options_and_formats_are_rejected() {
    let mut options = ExtractOptions::default();
    options.limits.max_chunk_chars = 0;
    assert!(matches!(
        extract_bytes("paper.txt", b"x", &options),
        Err(EtlError::InvalidOptions(_))
    ));
    assert!(matches!(
        extract_bytes("paper.bin", b"x", &ExtractOptions::default()),
        Err(EtlError::UnsupportedFormat(_))
    ));
    assert!(matches!(
        extract_bytes("paper.pdf", b"not a pdf", &ExtractOptions::default()),
        Err(EtlError::Parse { .. }) | Err(EtlError::NoText { .. })
    ));
}

#[test]
fn epub_and_docx_container_formats_are_extracted() {
    let epub = zip_bytes("OPS/chapter.xhtml", "<h1>Book title</h1><p>EPUB text.</p>");
    let docx = zip_bytes(
        "word/document.xml",
        "<w:document><w:p><w:t>DOCX text.</w:t></w:p></w:document>",
    );
    assert!(
        extract_bytes("book.epub", &epub, &ExtractOptions::default())
            .unwrap()
            .chunks
            .iter()
            .any(|c| c.text.contains("EPUB text"))
    );
    assert!(
        extract_bytes("paper.docx", &docx, &ExtractOptions::default())
            .unwrap()
            .chunks
            .iter()
            .any(|c| c.text.contains("DOCX text"))
    );
}

#[test]
fn container_expansion_limits_apply_to_epub_and_docx() {
    let epub = zip_bytes("OPS/chapter.xhtml", "<p>text</p>");
    let docx = zip_bytes("word/document.xml", "<w:p><w:t>text</w:t></w:p>");
    let mut options = ExtractOptions::default();
    options.limits.max_archive_bytes = 1;
    assert!(matches!(
        extract_bytes("book.epub", &epub, &options),
        Err(EtlError::InputLimit { .. })
    ));
    assert!(matches!(
        extract_bytes("paper.docx", &docx, &options),
        Err(EtlError::InputLimit { .. })
    ));
}

#[test]
fn html_ignores_executable_content_and_decodes_entities() {
    let html =
        b"<html><script>secret()</script><style>.x{}</style><h1>Title</h1><p>A &amp; B</p></html>";
    let result = extract_bytes("paper.html", html, &ExtractOptions::default()).unwrap();
    let text = result
        .chunks
        .iter()
        .map(|chunk| chunk.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(text.contains("A & B"));
    assert!(!text.contains("secret"));
}

#[test]
fn tex_commands_and_comments_are_removed() {
    let result = extract_bytes(
        "paper.tex",
        br"\section{Title}
% hidden comment
Visible text.",
        &ExtractOptions::default(),
    )
    .unwrap();
    assert!(result
        .chunks
        .iter()
        .any(|chunk| chunk.text.contains("Visible text")));
    assert!(!result
        .chunks
        .iter()
        .any(|chunk| chunk.text.contains("hidden comment")));
}

#[test]
fn path_extraction_hashes_the_input() {
    let path = std::env::temp_dir().join(format!("toth-etl-{}.txt", std::process::id()));
    fs::write(&path, "Title\n\nBody").unwrap();
    let result = extract_path(&path, &ExtractOptions::default()).unwrap();
    assert_eq!(result.source.byte_len, 11);
    assert_eq!(result.sha256.len(), 64);
    let _ = fs::remove_file(path);
}

fn zip_bytes(name: &str, content: &str) -> Vec<u8> {
    use std::io::Write;
    let cursor = std::io::Cursor::new(Vec::new());
    let mut writer = zip::ZipWriter::new(cursor);
    writer
        .start_file(name, zip::write::SimpleFileOptions::default())
        .unwrap();
    writer.write_all(content.as_bytes()).unwrap();
    writer.finish().unwrap().into_inner()
}

// ── PDF metadata hardening fixtures ──────────────────────────────────────

fn fixture_path(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("testdata")
        .join(name)
}

fn extract_fixture(name: &str) -> toth_etl::ExtractedDocument {
    let path = fixture_path(name);
    if !path.exists() {
        panic!("missing fixture {name}; run the fixture copy step in the build");
    }
    extract_path(&path, &ExtractOptions::default()).unwrap()
}

#[test]
fn bytes_mode_preserves_pdf_metadata() {
    // Regression: multipart/bytes ingestion must read the PDF Info dict and
    // XMP from memory; previously only the filename was used, so authors
    // were silently dropped for every bytes upload.
    let path = fixture_path("alfonso-2021.pdf");
    let bytes = fs::read(&path).unwrap();
    let doc = extract_bytes("alfonso-2021.pdf", &bytes, &ExtractOptions::default()).unwrap();
    let meta = &doc.metadata;
    assert!(
        meta.title
            .contains("Gold Characterization of the San Luis Alta Mine")
            || meta
                .title
                .contains("Gold Characterization Of The San Luis Alta Mine"),
        "unexpected title: {:?}",
        meta.title
    );
    let authors = meta.authors.join(" ");
    assert!(
        authors.contains("Alfonso"),
        "bytes-mode extraction must preserve authors, got: {authors:?}"
    );
    assert!(!authors.contains('\u{0}'), "authors contain NUL bytes");
}

#[test]
fn alfonso_2021_pdf_metadata_is_decoded_utf16() {
    let doc = extract_fixture("alfonso-2021.pdf");
    assert_eq!(doc.source.format, DocumentFormat::Pdf);
    let meta = &doc.metadata;
    assert!(
        meta.title
            .contains("Gold Characterization of the San Luis Alta Mine")
            || meta
                .title
                .contains("Gold Characterization Of The San Luis Alta Mine"),
        "unexpected title: {:?}",
        meta.title
    );
    assert!(!meta.title.contains('\u{0}'), "title contains NUL bytes");
    assert!(
        !meta.title.contains("microsoft word"),
        "title is a Word artifact"
    );
    let authors = meta.authors.join(" ");
    assert!(
        authors.contains("Alfonso"),
        "authors should contain 'Alfonso', got: {authors:?}"
    );
    assert!(!authors.contains('\u{0}'), "authors contain NUL bytes");
    if let Some(journal) = &meta.journal {
        assert!(
            !journal.contains("Alfonso") && !journal.contains("Ccolqque"),
            "journal must not be polluted with the author list, got: {journal:?}"
        );
    }
}

#[test]
fn suriname_pdf_title_is_not_an_institution_heading() {
    let doc = extract_fixture("suriname-agm.pdf");
    let meta = &doc.metadata;
    assert!(
        !meta.title.contains("United Nations Industrial Development"),
        "institution heading won over the real title: {:?}",
        meta.title
    );
    assert!(
        meta.title.contains("Suriname"),
        "title should mention Suriname, got: {:?}",
        meta.title
    );
}

#[test]
fn suriname_pdf_title_falls_back_to_text() {
    let doc = extract_fixture("suriname-agm.pdf");
    assert_eq!(doc.source.format, DocumentFormat::Pdf);
    let meta = &doc.metadata;
    assert!(
        !meta
            .title
            .contains("Microsoft Word - surinamerep-nomap.doc"),
        "Word-artifact title leaked through: {:?}",
        meta.title
    );
    assert!(
        !meta.title.is_empty(),
        "title must fall back to a reasonable text line"
    );
    assert!(
        meta.title.len() > 2,
        "title is implausibly short: {:?}",
        meta.title
    );
}
