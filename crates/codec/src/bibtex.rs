use nib_etl::metadata::{
    CanonicalMetadata, Creator, CreatorRole, FieldProvenance, Identifier, IdentifierKind,
};
use std::collections::BTreeMap;
use std::path::Path;

use crate::error::CodecError;
use crate::types::{classify_document_type, empty_canonical_metadata, parse_document_type};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BibtexAttachment {
    pub title: String,
    pub path: String,
    pub mime_type: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BibtexRecord {
    pub metadata: CanonicalMetadata,
    pub attachments: Vec<BibtexAttachment>,
}

/// Render BibTeX for a single CanonicalMetadata record.
pub fn render_bibtex(meta: &CanonicalMetadata, cite_key: Option<&str>) -> String {
    render_bibtex_with_attachments(meta, cite_key, &[])
}

pub fn render_bibtex_with_attachments(
    meta: &CanonicalMetadata,
    cite_key: Option<&str>,
    attachments: &[BibtexAttachment],
) -> String {
    let mut doc_type = "";
    if let Some(ref st) = meta.source_type {
        if !st.trim().is_empty() {
            if let Some(dt) = parse_document_type(st) {
                doc_type = dt;
            }
        }
    }
    if doc_type.is_empty() {
        doc_type = classify_document_type(meta);
    }

    let entry_type = match doc_type {
        "article" | "book-review" | "data-paper" | "editorial" | "erratum" | "letter"
        | "peer-review" | "retraction" | "review" | "software-paper" => "article",
        "book" => "book",
        "book-chapter" | "reference-entry" => "incollection",
        "conference-paper" | "conference-abstract" => "inproceedings",
        "dissertation" => "phdthesis",
        "standard" | "report" => "techreport",
        _ => "misc",
    };

    let key = if let Some(k) = cite_key {
        let trimmed = k.trim();
        if trimmed.is_empty() {
            auto_generate_cite_key(meta)
        } else {
            trimmed.to_string()
        }
    } else {
        auto_generate_cite_key(meta)
    };

    let mut fields: Vec<(&str, String)> = Vec::new();

    // Title
    if !meta.title.trim().is_empty() {
        fields.push(("title", escape_bibtex(&meta.title)));
    }

    // Authors
    if !meta.authors.is_empty() {
        let escaped: Vec<String> = meta.authors.iter().map(|a| escape_bibtex(a)).collect();
        fields.push(("author", escaped.join(" and ")));
    }

    // Editors
    if !meta.editors.is_empty() {
        let escaped: Vec<String> = meta.editors.iter().map(|e| escape_bibtex(e)).collect();
        fields.push(("editor", escaped.join(" and ")));
    }

    // Journal / Container Title / Book Title
    match doc_type {
        "article" | "book-review" | "data-paper" | "editorial" | "erratum" | "letter"
        | "peer-review" | "retraction" | "review" | "software-paper" => {
            if let Some(ref j) = meta.journal {
                if !j.trim().is_empty() {
                    fields.push(("journal", escape_bibtex(j)));
                }
            }
        }
        "book-chapter" | "reference-entry" => {
            if let Some(ref bt) = meta.book_title {
                if !bt.trim().is_empty() {
                    fields.push(("booktitle", escape_bibtex(bt)));
                }
            } else if let Some(ref j) = meta.journal {
                if !j.trim().is_empty() {
                    fields.push(("booktitle", escape_bibtex(j)));
                }
            }
        }
        "conference-paper" | "conference-abstract" => {
            if let Some(ref cn) = meta.conference_name {
                if !cn.trim().is_empty() {
                    fields.push(("booktitle", escape_bibtex(cn)));
                }
            } else if let Some(ref j) = meta.journal {
                if !j.trim().is_empty() {
                    fields.push(("booktitle", escape_bibtex(j)));
                }
            }
        }
        _ => {
            if let Some(ref j) = meta.journal {
                if !j.trim().is_empty() {
                    fields.push(("journal", escape_bibtex(j)));
                }
            }
        }
    }

    // Year
    if let Some(year) = meta.year {
        fields.push(("year", year.to_string()));
    }

    // Volume
    if let Some(ref v) = meta.volume {
        if !v.trim().is_empty() {
            fields.push(("volume", escape_bibtex(v)));
        }
    }

    // Issue / Number
    if let Some(ref i) = meta.issue {
        if !i.trim().is_empty() {
            fields.push(("number", escape_bibtex(i)));
        }
    } else if let Some(ref rep) = meta.report_number {
        if !rep.trim().is_empty() {
            fields.push(("number", escape_bibtex(rep)));
        }
    }

    // Pages
    if let Some(ref p) = meta.pages {
        if !p.trim().is_empty() {
            fields.push(("pages", escape_bibtex(p)));
        }
    }

    // Publisher
    if let Some(ref publ) = meta.publisher {
        if !publ.trim().is_empty() {
            fields.push(("publisher", escape_bibtex(publ)));
        }
    }

    // Institution
    if let Some(ref inst) = meta.institution {
        if !inst.trim().is_empty() {
            fields.push(("institution", escape_bibtex(inst)));
        }
    }

    // DOI
    if let Some(ref doi) = meta.doi {
        if !doi.trim().is_empty() {
            fields.push(("doi", escape_bibtex(doi)));
        }
    }

    // ISBN / ISSN
    if let Some(ref isbn) = meta.isbn {
        if !isbn.trim().is_empty() {
            fields.push(("isbn", escape_bibtex(isbn)));
        }
    }
    if let Some(ref issn) = meta.issn {
        if !issn.trim().is_empty() {
            fields.push(("issn", escape_bibtex(issn)));
        }
    }

    // URL
    if let Some(ref url) = meta.url {
        if !url.trim().is_empty() {
            if doc_type == "libguides" {
                fields.push(("howpublished", format!("\\url{{{}}}", url.trim())));
            } else {
                fields.push(("url", escape_bibtex(url)));
            }
        }
    }

    // Abstract / Note
    if doc_type == "preprint" {
        fields.push(("note", "Preprint".to_string()));
    }
    if let Some(ref abs) = meta.abstract_text {
        if !abs.trim().is_empty() {
            fields.push(("abstract", escape_bibtex(abs)));
        }
    }

    // Nib exact type marker
    fields.push(("nib_type", doc_type.to_string()));

    if !attachments.is_empty() {
        let file_value = attachments
            .iter()
            .map(|attachment| {
                [
                    encode_zotero_file_component(&attachment.title),
                    encode_zotero_file_component(&attachment.path),
                    encode_zotero_file_component(&attachment.mime_type),
                ]
                .join(":")
            })
            .collect::<Vec<_>>()
            .join(";");
        fields.push(("file", file_value));
    }

    let mut out = String::new();
    out.push('@');
    out.push_str(entry_type);
    out.push('{');
    out.push_str(&key);
    out.push_str(",\n");

    for (k, v) in fields {
        out.push_str(&format!("  {} = {{{}}},\n", k, v));
    }

    out.push('}');
    out
}

fn encode_zotero_file_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.chars() {
        if matches!(character, '\\' | ':' | ';' | '$') {
            out.push('\\');
        }
        out.push(character);
    }
    out
}

pub fn auto_generate_cite_key(meta: &CanonicalMetadata) -> String {
    let surname = if let Some(author) = meta.authors.first() {
        extract_surname(author)
    } else {
        "Unknown".to_string()
    };

    let year_str = if let Some(y) = meta.year {
        y.to_string()
    } else {
        "nd".to_string()
    };

    let cs = normalize_cite_key_part(&surname);
    if cs.is_empty() {
        format!("ref{}", year_str)
    } else {
        format!("{}{}", cs, year_str)
    }
}

fn normalize_cite_key_part(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

fn extract_surname(full_name: &str) -> String {
    let trimmed = full_name.trim();
    if trimmed.is_empty() {
        return "Unknown".to_string();
    }
    if let Some(idx) = trimmed.find(',') {
        return trimmed[..idx].trim().to_string();
    }
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if let Some(last) = parts.last() {
        last.to_string()
    } else {
        "Unknown".to_string()
    }
}

pub fn escape_bibtex(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '~' => out.push_str("\\textasciitilde{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            '&' | '%' | '$' | '#' | '_' | '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

pub fn unescape_bibtex(s: &str) -> String {
    let s = s
        .replace("\\textbackslash{}", "\\")
        .replace("\\textasciitilde{}", "~")
        .replace("\\textasciicircum{}", "^");
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(&next) = chars.peek() {
                if matches!(next, '&' | '%' | '$' | '#' | '_' | '{' | '}' | '\\') {
                    out.push(next);
                    chars.next();
                    continue;
                }
            }
        }
        out.push(c);
    }
    out
}

/// Parse BibTeX content into a vector of CanonicalMetadata records.
pub fn parse_bibtex(content: &str) -> Result<Vec<CanonicalMetadata>, CodecError> {
    Ok(parse_bibtex_with_attachments(content)?
        .into_iter()
        .map(|record| record.metadata)
        .collect())
}

pub fn parse_bibtex_with_attachments(content: &str) -> Result<Vec<BibtexRecord>, CodecError> {
    let mut entries = Vec::new();
    let mut chars = content.chars().peekable();

    while let Some(&c) = chars.peek() {
        if c == '@' {
            chars.next(); // consume '@'
            let mut entry_type = String::new();
            while let Some(&ch) = chars.peek() {
                if ch.is_alphanumeric() || ch == '_' || ch == '-' {
                    entry_type.push(ch);
                    chars.next();
                } else {
                    break;
                }
            }

            // Skip whitespace
            while let Some(&ch) = chars.peek() {
                if ch.is_whitespace() {
                    chars.next();
                } else {
                    break;
                }
            }

            // Must be '{' or '('
            let open_delim = match chars.next() {
                Some('{') => '{',
                Some('(') => '(',
                _ => continue,
            };
            let close_delim = if open_delim == '{' { '}' } else { ')' };

            // Read cite key
            let mut cite_key = String::new();
            while let Some(&ch) = chars.peek() {
                if ch == ',' || ch == close_delim || ch.is_whitespace() {
                    break;
                }
                cite_key.push(ch);
                chars.next();
            }

            // Skip until comma or close delim
            while let Some(&ch) = chars.peek() {
                if ch == ',' {
                    chars.next();
                    break;
                } else if ch == close_delim {
                    break;
                } else {
                    chars.next();
                }
            }

            // Read fields
            let mut fields: BTreeMap<String, String> = BTreeMap::new();
            loop {
                // Skip whitespace and comments
                while let Some(&ch) = chars.peek() {
                    if ch.is_whitespace() || ch == ',' {
                        chars.next();
                    } else {
                        break;
                    }
                }

                if let Some(&ch) = chars.peek() {
                    if ch == close_delim {
                        chars.next();
                        break;
                    }
                } else {
                    break;
                }

                // Read field name
                let mut field_name = String::new();
                while let Some(&ch) = chars.peek() {
                    if ch.is_alphanumeric() || ch == '_' || ch == '-' {
                        field_name.push(ch.to_ascii_lowercase());
                        chars.next();
                    } else {
                        break;
                    }
                }

                if field_name.is_empty() {
                    chars.next();
                    continue;
                }

                // Skip whitespace to '='
                while let Some(&ch) = chars.peek() {
                    if ch.is_whitespace() {
                        chars.next();
                    } else {
                        break;
                    }
                }

                if chars.peek() == Some(&'=') {
                    chars.next();
                } else {
                    continue;
                }

                // Skip whitespace to value
                while let Some(&ch) = chars.peek() {
                    if ch.is_whitespace() {
                        chars.next();
                    } else {
                        break;
                    }
                }

                // Read value (bracketed {...}, quoted "...", or bare number/string)
                let mut field_value = String::new();
                if let Some(&ch) = chars.peek() {
                    if ch == '{' {
                        chars.next();
                        let mut depth = 1;
                        for c in chars.by_ref() {
                            if c == '{' {
                                depth += 1;
                                field_value.push(c);
                            } else if c == '}' {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                                field_value.push(c);
                            } else {
                                field_value.push(c);
                            }
                        }
                    } else if ch == '"' {
                        chars.next();
                        while let Some(c) = chars.next() {
                            if c == '"' {
                                break;
                            } else if c == '\\' {
                                if let Some(next) = chars.next() {
                                    field_value.push('\\');
                                    field_value.push(next);
                                }
                            } else {
                                field_value.push(c);
                            }
                        }
                    } else {
                        // Bare token
                        while let Some(&c) = chars.peek() {
                            if c == ',' || c == close_delim || c.is_whitespace() {
                                break;
                            }
                            field_value.push(c);
                            chars.next();
                        }
                    }
                }

                let value = if field_name == "file" {
                    field_value.trim().to_string()
                } else {
                    unescape_bibtex(field_value.trim())
                };
                fields.insert(field_name, value);
            }

            let attachments = fields
                .get("file")
                .map(|value| parse_zotero_file_field(value))
                .unwrap_or_default();
            if let Some(meta) = bibtex_fields_to_canonical(&entry_type, fields) {
                entries.push(BibtexRecord {
                    metadata: meta,
                    attachments,
                });
            }
        } else {
            chars.next();
        }
    }

    if entries.is_empty() {
        return Err(CodecError::EmptyDocument);
    }

    Ok(entries)
}

fn parse_zotero_file_field(value: &str) -> Vec<BibtexAttachment> {
    split_escaped(value, ';')
        .into_iter()
        .filter_map(|entry| {
            let components = split_escaped(&entry, ':')
                .into_iter()
                .map(|component| decode_zotero_component(&component))
                .collect::<Vec<_>>();
            let path_index = if components.len() >= 2 { 1 } else { 0 };
            let path = components.get(path_index)?.trim().to_string();
            if path.is_empty() {
                return None;
            }

            Some(BibtexAttachment {
                title: if path_index == 1 {
                    components.first().cloned().unwrap_or_default()
                } else {
                    Path::new(&path)
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("Attachment")
                        .to_string()
                },
                path,
                mime_type: components.get(2).cloned().unwrap_or_default(),
            })
        })
        .collect()
}

fn split_escaped(value: &str, delimiter: char) -> Vec<String> {
    let mut components = Vec::new();
    let mut current = String::new();
    let mut chars = value.chars();

    while let Some(character) = chars.next() {
        if character == '\\' {
            if let Some(next) = chars.next() {
                if next == delimiter {
                    current.push(next);
                } else {
                    current.push('\\');
                    current.push(next);
                }
            } else {
                current.push('\\');
            }
        } else if character == delimiter {
            components.push(current);
            current = String::new();
        } else {
            current.push(character);
        }
    }

    components.push(current);
    components
}

fn decode_zotero_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(character) = chars.next() {
        if character == '\\' {
            if let Some(next) = chars.next() {
                if matches!(next, '\\' | ':' | ';' | '$') {
                    out.push(next);
                } else {
                    out.push('\\');
                    out.push(next);
                }
            } else {
                out.push('\\');
            }
        } else {
            out.push(character);
        }
    }
    out
}

fn bibtex_fields_to_canonical(
    entry_type: &str,
    fields: BTreeMap<String, String>,
) -> Option<CanonicalMetadata> {
    let title = fields.get("title")?.trim().to_string();
    if title.is_empty() {
        return None;
    }

    let mut meta = empty_canonical_metadata();
    meta.title = title;

    let source_type = if let Some(tt) = fields
        .get("nib_type")
        .or_else(|| fields.get("nib-type"))
        .or_else(|| fields.get("nib_source_type"))
    {
        if let Some(dt) = parse_document_type(tt) {
            dt
        } else {
            map_bibtex_entry_type(entry_type)
        }
    } else {
        map_bibtex_entry_type(entry_type)
    };
    meta.source_type = Some(source_type.to_string());

    if let Some(author_str) = fields.get("author") {
        for a in author_str.split(" and ") {
            let trimmed = a.trim();
            if !trimmed.is_empty() {
                meta.authors.push(trimmed.to_string());
                meta.creators.push(Creator {
                    name: trimmed.to_string(),
                    role: CreatorRole::Author,
                });
            }
        }
    }

    if let Some(editor_str) = fields.get("editor") {
        for e in editor_str.split(" and ") {
            let trimmed = e.trim();
            if !trimmed.is_empty() {
                meta.editors.push(trimmed.to_string());
                meta.creators.push(Creator {
                    name: trimmed.to_string(),
                    role: CreatorRole::Editor,
                });
            }
        }
    }

    if let Some(year_str) = fields.get("year") {
        if let Ok(y) = year_str.trim().parse::<i32>() {
            meta.year = Some(y);
        }
    }

    if let Some(journal) = fields.get("journal") {
        if !journal.trim().is_empty() {
            meta.journal = Some(journal.trim().to_string());
        }
    }

    if let Some(booktitle) = fields.get("booktitle") {
        if !booktitle.trim().is_empty() {
            if source_type == "conference-paper" {
                meta.conference_name = Some(booktitle.trim().to_string());
            } else {
                meta.book_title = Some(booktitle.trim().to_string());
            }
        }
    }

    if let Some(vol) = fields.get("volume") {
        if !vol.trim().is_empty() {
            meta.volume = Some(vol.trim().to_string());
        }
    }

    if let Some(num) = fields.get("number") {
        if !num.trim().is_empty() {
            meta.issue = Some(num.trim().to_string());
        }
    }

    if let Some(pages) = fields.get("pages") {
        if !pages.trim().is_empty() {
            meta.pages = Some(pages.trim().to_string());
        }
    }

    if let Some(publ) = fields.get("publisher") {
        if !publ.trim().is_empty() {
            meta.publisher = Some(publ.trim().to_string());
        }
    }

    if let Some(inst) = fields.get("institution") {
        if !inst.trim().is_empty() {
            meta.institution = Some(inst.trim().to_string());
        }
    }

    if let Some(doi) = fields.get("doi") {
        let trimmed = doi.trim();
        if !trimmed.is_empty() {
            meta.doi = Some(trimmed.to_string());
            meta.identifiers.push(Identifier {
                kind: IdentifierKind::Doi,
                value: trimmed.to_string(),
            });
        }
    }

    if let Some(isbn) = fields.get("isbn") {
        let trimmed = isbn.trim();
        if !trimmed.is_empty() {
            meta.isbn = Some(trimmed.to_string());
            meta.identifiers.push(Identifier {
                kind: IdentifierKind::Isbn,
                value: trimmed.to_string(),
            });
        }
    }

    if let Some(issn) = fields.get("issn") {
        let trimmed = issn.trim();
        if !trimmed.is_empty() {
            meta.issn = Some(trimmed.to_string());
            meta.identifiers.push(Identifier {
                kind: IdentifierKind::Issn,
                value: trimmed.to_string(),
            });
        }
    }

    if let Some(url) = fields.get("url") {
        if !url.trim().is_empty() {
            meta.url = Some(url.trim().to_string());
        }
    }

    if let Some(abs) = fields.get("abstract") {
        if !abs.trim().is_empty() {
            meta.abstract_text = Some(abs.trim().to_string());
        }
    }

    if let Some(kw) = fields.get("keywords") {
        for k in kw.split(',') {
            let trimmed = k.trim();
            if !trimmed.is_empty() {
                meta.topics.push(trimmed.to_string());
            }
        }
    }

    for field in &[
        "title",
        "author",
        "editor",
        "year",
        "journal",
        "volume",
        "number",
        "pages",
        "publisher",
        "institution",
        "doi",
        "isbn",
        "issn",
        "url",
        "abstract",
        "keywords",
    ] {
        meta.provenance.insert(
            field.to_string(),
            FieldProvenance {
                source: "bibtex".to_string(),
                field: field.to_string(),
            },
        );
    }

    Some(meta)
}

fn map_bibtex_entry_type(entry_type: &str) -> &'static str {
    match entry_type.to_ascii_lowercase().as_str() {
        "article" => "article",
        "book" => "book",
        "incollection" => "book-chapter",
        "inproceedings" | "conference" => "conference-paper",
        "thesis" | "phdthesis" | "mastersthesis" => "dissertation",
        "techreport" => "report",
        "preprint" => "preprint",
        "dataset" => "dataset",
        "standard" => "standard",
        "software" => "software",
        _ => "other",
    }
}
