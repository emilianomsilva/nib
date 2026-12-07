use nib_etl::metadata::{
    CanonicalMetadata, Creator, CreatorRole, FieldProvenance, Identifier, IdentifierKind,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::CodecError;
use crate::types::{classify_document_type, empty_canonical_metadata, parse_document_type};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CslName {
    #[serde(default)]
    pub family: Option<String>,
    #[serde(default)]
    pub given: Option<String>,
    #[serde(default)]
    pub literal: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CslIssued {
    #[serde(rename = "date-parts", default)]
    pub date_parts: Vec<Vec<i32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CslItem {
    #[serde(default)]
    pub id: Option<Value>,
    #[serde(rename = "type", default)]
    pub item_type: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub author: Option<Vec<CslName>>,
    #[serde(default)]
    pub editor: Option<Vec<CslName>>,
    #[serde(default)]
    pub issued: Option<CslIssued>,
    #[serde(rename = "DOI", default)]
    pub doi: Option<String>,
    #[serde(rename = "ISBN", default)]
    pub isbn: Option<String>,
    #[serde(rename = "ISSN", default)]
    pub issn: Option<String>,
    #[serde(rename = "URL", default)]
    pub url: Option<String>,
    #[serde(rename = "container-title", default)]
    pub container_title: Option<String>,
    #[serde(rename = "collection-title", default)]
    pub collection_title: Option<String>,
    #[serde(rename = "collection-number", default)]
    pub collection_number: Option<Value>,
    #[serde(default)]
    pub volume: Option<Value>,
    #[serde(default)]
    pub issue: Option<Value>,
    #[serde(default)]
    pub page: Option<Value>,
    #[serde(default)]
    pub publisher: Option<String>,
    #[serde(rename = "publisher-place", default)]
    pub publisher_place: Option<String>,
    #[serde(default)]
    pub abstract_text: Option<String>,
    #[serde(rename = "abstract", default)]
    pub csl_abstract: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub keyword: Option<Value>,
    #[serde(default)]
    pub nib_type: Option<String>,
}

/// Render a CSL-JSON Value object for a single CanonicalMetadata record.
pub fn render_csl_json(meta: &CanonicalMetadata) -> Value {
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

    let csl_type = match doc_type {
        "article" | "data-paper" | "software-paper" | "review" | "book-review" | "editorial"
        | "erratum" | "letter" | "peer-review" | "retraction" => "article-journal",
        "book" => "book",
        "book-chapter" | "reference-entry" => "chapter",
        "conference-paper" | "conference-abstract" => "paper-conference",
        "dissertation" => "thesis",
        "preprint" => "manuscript",
        "dataset" => "dataset",
        "standard" => "standard",
        "report" => "report",
        "software" => "software",
        "libguides" => "webpage",
        _ => "article",
    };

    let mut map = Map::new();
    map.insert("type".to_string(), Value::String(csl_type.to_string()));
    map.insert("id".to_string(), Value::String(csl_id(meta)));
    map.insert("nib_type".to_string(), Value::String(doc_type.to_string()));

    if !meta.title.trim().is_empty() {
        map.insert("title".to_string(), Value::String(meta.title.clone()));
    }

    if !meta.authors.is_empty() {
        let authors_json: Vec<Value> = meta
            .authors
            .iter()
            .map(|name| parse_csl_author(name))
            .collect();
        map.insert("author".to_string(), Value::Array(authors_json));
    }

    if !meta.editors.is_empty() {
        let editors_json: Vec<Value> = meta
            .editors
            .iter()
            .map(|name| parse_csl_author(name))
            .collect();
        map.insert("editor".to_string(), Value::Array(editors_json));
    }

    if let Some(year) = meta.year {
        let mut issued_map = Map::new();
        issued_map.insert(
            "date-parts".to_string(),
            Value::Array(vec![Value::Array(vec![Value::Number(year.into())])]),
        );
        map.insert("issued".to_string(), Value::Object(issued_map));
    }

    if let Some(ref doi) = meta.doi {
        if !doi.trim().is_empty() {
            map.insert("DOI".to_string(), Value::String(doi.clone()));
        }
    }
    if let Some(ref isbn) = meta.isbn {
        if !isbn.trim().is_empty() {
            map.insert("ISBN".to_string(), Value::String(isbn.clone()));
        }
    }
    if let Some(ref issn) = meta.issn {
        if !issn.trim().is_empty() {
            map.insert("ISSN".to_string(), Value::String(issn.clone()));
        }
    }

    match doc_type {
        "book-chapter" => {
            if let Some(ref bt) = meta.book_title {
                if !bt.trim().is_empty() {
                    map.insert("container-title".to_string(), Value::String(bt.clone()));
                }
            } else if let Some(ref j) = meta.journal {
                if !j.trim().is_empty() {
                    map.insert("container-title".to_string(), Value::String(j.clone()));
                }
            }
        }
        "conference-paper" => {
            if let Some(ref cn) = meta.conference_name {
                if !cn.trim().is_empty() {
                    map.insert("container-title".to_string(), Value::String(cn.clone()));
                }
            } else if let Some(ref j) = meta.journal {
                if !j.trim().is_empty() {
                    map.insert("container-title".to_string(), Value::String(j.clone()));
                }
            }
        }
        _ => {
            if let Some(ref j) = meta.journal {
                if !j.trim().is_empty() {
                    map.insert("container-title".to_string(), Value::String(j.clone()));
                }
            }
        }
    }

    if let Some(ref v) = meta.volume {
        if !v.trim().is_empty() {
            map.insert("volume".to_string(), Value::String(v.clone()));
        }
    }
    if let Some(ref i) = meta.issue {
        if !i.trim().is_empty() {
            map.insert("issue".to_string(), Value::String(i.clone()));
        }
    }
    if let Some(ref p) = meta.pages {
        if !p.trim().is_empty() {
            map.insert("page".to_string(), Value::String(p.clone()));
        }
    }
    if let Some(ref publ) = meta.publisher {
        if !publ.trim().is_empty() {
            map.insert("publisher".to_string(), Value::String(publ.clone()));
        }
    }
    if let Some(ref url) = meta.url {
        if !url.trim().is_empty() {
            map.insert("URL".to_string(), Value::String(url.clone()));
        }
    } else if let Some(ref pdf) = meta.oa_pdf_url {
        if !pdf.trim().is_empty() {
            map.insert("URL".to_string(), Value::String(pdf.clone()));
        }
    }
    if let Some(ref abs) = meta.abstract_text {
        if !abs.trim().is_empty() {
            map.insert("abstract".to_string(), Value::String(abs.clone()));
        }
    }

    Value::Object(map)
}

/// Render a CSL-JSON array for a slice of CanonicalMetadata records.
pub fn render_csl_json_collection(metas: &[CanonicalMetadata]) -> Value {
    let array: Vec<Value> = metas.iter().map(render_csl_json).collect();
    Value::Array(array)
}

fn csl_id(meta: &CanonicalMetadata) -> String {
    if let Some(ref doi) = meta.doi {
        let trimmed = doi.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if let Some(ref arxiv) = meta.arxiv_id {
        let trimmed = arxiv.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if let Some(ref isbn) = meta.isbn {
        let trimmed = isbn.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }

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

    let title_part = normalize_cite_key_part(&meta.title);
    if !title_part.is_empty() {
        return format!(
            "{}{}-{}",
            normalize_cite_key_part(&surname),
            year_str,
            title_part
        );
    }

    let cs = normalize_cite_key_part(&surname);
    if cs.is_empty() {
        "item-unknown".to_string()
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

fn parse_csl_author(name: &str) -> Value {
    let trimmed = name.trim();
    let mut map = Map::new();
    if trimmed.is_empty() {
        map.insert("family".to_string(), Value::String(String::new()));
        map.insert("given".to_string(), Value::String(String::new()));
        return Value::Object(map);
    }

    if let Some(idx) = trimmed.find(',') {
        let last = trimmed[..idx].trim();
        let first = trimmed[idx + 1..].trim();
        map.insert("family".to_string(), Value::String(last.to_string()));
        map.insert("given".to_string(), Value::String(first.to_string()));
        return Value::Object(map);
    }

    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.len() == 1 {
        map.insert("family".to_string(), Value::String(parts[0].to_string()));
        map.insert("given".to_string(), Value::String(String::new()));
        return Value::Object(map);
    }

    let family = parts[parts.len() - 1];
    let given = parts[..parts.len() - 1].join(" ");
    map.insert("family".to_string(), Value::String(family.to_string()));
    map.insert("given".to_string(), Value::String(given));
    Value::Object(map)
}

#[derive(Deserialize)]
struct MetadataWrapper {
    metadata: CanonicalMetadata,
}

/// Parse CSL-JSON or CanonicalMetadata JSON content into a vector of CanonicalMetadata records.
pub fn parse_csl_json(content: &str) -> Result<Vec<CanonicalMetadata>, CodecError> {
    if let Ok(meta) = serde_json::from_str::<CanonicalMetadata>(content) {
        if !meta.title.trim().is_empty() {
            return Ok(vec![meta]);
        }
    }

    if let Ok(wrapper) = serde_json::from_str::<MetadataWrapper>(content) {
        if !wrapper.metadata.title.trim().is_empty() {
            return Ok(vec![wrapper.metadata]);
        }
    }

    let parsed_val: Value = serde_json::from_str(content)?;
    let items: Vec<CslItem> = match parsed_val {
        Value::Array(_) => serde_json::from_value(parsed_val)?,
        Value::Object(_) => {
            let single: CslItem = serde_json::from_value(parsed_val)?;
            vec![single]
        }
        _ => return Err(CodecError::EmptyDocument),
    };

    let mut out = Vec::new();
    for it in items {
        let title = it.title.unwrap_or_default().trim().to_string();
        if title.is_empty() {
            continue;
        }

        let mut meta = empty_canonical_metadata();
        meta.title = title;

        let st = if let Some(ref tt) = it.nib_type {
            if let Some(dt) = parse_document_type(tt) {
                dt
            } else {
                source_type_from_csl(it.item_type.as_deref().unwrap_or(""))
            }
        } else {
            source_type_from_csl(it.item_type.as_deref().unwrap_or(""))
        };
        meta.source_type = Some(st.to_string());

        if let Some(authors) = it.author {
            for a in authors {
                let name = render_csl_name(&a);
                if !name.is_empty() {
                    meta.authors.push(name.clone());
                    meta.creators.push(Creator {
                        name,
                        role: CreatorRole::Author,
                    });
                }
            }
        }

        if let Some(editors) = it.editor {
            for e in editors {
                let name = render_csl_name(&e);
                if !name.is_empty() {
                    meta.editors.push(name.clone());
                    meta.creators.push(Creator {
                        name,
                        role: CreatorRole::Editor,
                    });
                }
            }
        }

        if let Some(issued) = it.issued {
            if let Some(first_date) = issued.date_parts.first() {
                if let Some(&year) = first_date.first() {
                    meta.year = Some(year);
                }
            }
        }

        if let Some(doi) = it.doi {
            let trimmed = doi.trim();
            if !trimmed.is_empty() {
                meta.doi = Some(trimmed.to_string());
                meta.identifiers.push(Identifier {
                    kind: IdentifierKind::Doi,
                    value: trimmed.to_string(),
                });
            }
        }

        if let Some(isbn) = it.isbn {
            let trimmed = isbn.trim();
            if !trimmed.is_empty() {
                meta.isbn = Some(trimmed.to_string());
                meta.identifiers.push(Identifier {
                    kind: IdentifierKind::Isbn,
                    value: trimmed.to_string(),
                });
            }
        }

        if let Some(issn) = it.issn {
            let trimmed = issn.trim();
            if !trimmed.is_empty() {
                meta.issn = Some(trimmed.to_string());
                meta.identifiers.push(Identifier {
                    kind: IdentifierKind::Issn,
                    value: trimmed.to_string(),
                });
            }
        }

        if let Some(url) = it.url {
            let trimmed = url.trim();
            if !trimmed.is_empty() {
                meta.url = Some(trimmed.to_string());
            }
        }

        if let Some(ct) = it.container_title {
            let trimmed = ct.trim();
            if !trimmed.is_empty() {
                meta.journal = Some(trimmed.to_string());
                meta.container_title = Some(trimmed.to_string());
            }
        }

        if let Some(ct) = it.collection_title {
            let trimmed = ct.trim();
            if !trimmed.is_empty() {
                meta.series = Some(trimmed.to_string());
            }
        }

        if let Some(vol) = it.volume {
            let s = value_to_string(&vol);
            if !s.is_empty() {
                meta.volume = Some(s);
            }
        }

        if let Some(iss) = it.issue {
            let s = value_to_string(&iss);
            if !s.is_empty() {
                meta.issue = Some(s);
            }
        }

        if let Some(page) = it.page {
            let s = value_to_string(&page);
            if !s.is_empty() {
                meta.pages = Some(s);
            }
        }

        if let Some(publ) = it.publisher {
            let trimmed = publ.trim();
            if !trimmed.is_empty() {
                meta.publisher = Some(trimmed.to_string());
            }
        }

        if let Some(abs) = it.csl_abstract.or(it.abstract_text) {
            let trimmed = abs.trim();
            if !trimmed.is_empty() {
                meta.abstract_text = Some(trimmed.to_string());
            }
        }

        if let Some(lang) = it.language {
            let trimmed = lang.trim();
            if !trimmed.is_empty() {
                meta.language = Some(trimmed.to_string());
            }
        }

        if let Some(kw_val) = it.keyword {
            match kw_val {
                Value::String(s) => {
                    for part in s.split(&[',', ';'][..]) {
                        let trimmed = part.trim();
                        if !trimmed.is_empty() {
                            meta.topics.push(trimmed.to_string());
                        }
                    }
                }
                Value::Array(arr) => {
                    for v in arr {
                        if let Value::String(s) = v {
                            let trimmed = s.trim();
                            if !trimmed.is_empty() {
                                meta.topics.push(trimmed.to_string());
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        for field in &[
            "title",
            "authors",
            "year",
            "doi",
            "isbn",
            "issn",
            "url",
            "journal",
            "volume",
            "issue",
            "pages",
            "publisher",
            "abstract_text",
            "language",
            "topics",
        ] {
            meta.provenance.insert(
                field.to_string(),
                FieldProvenance {
                    source: "csl-json".to_string(),
                    field: field.to_string(),
                },
            );
        }

        out.push(meta);
    }

    if out.is_empty() {
        return Err(CodecError::EmptyDocument);
    }

    Ok(out)
}

fn value_to_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn render_csl_name(n: &CslName) -> String {
    if let Some(ref lit) = n.literal {
        let trimmed = lit.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    let family = n.family.as_deref().unwrap_or("").trim();
    let given = n.given.as_deref().unwrap_or("").trim();

    if family.is_empty() {
        given.to_string()
    } else if given.is_empty() {
        family.to_string()
    } else {
        format!("{} {}", given, family)
    }
}

fn source_type_from_csl(t: &str) -> &'static str {
    match t.trim().to_lowercase().as_str() {
        "article-journal" | "article-magazine" | "article-newspaper" | "article" => "article",
        "book" => "book",
        "chapter" => "book-chapter",
        "paper-conference" => "conference-paper",
        "thesis" => "dissertation",
        "report" => "report",
        "webpage" | "post-weblog" => "libguides",
        "dataset" => "dataset",
        "standard" => "standard",
        "manuscript" => "preprint",
        "software" => "software",
        _ => "other",
    }
}
