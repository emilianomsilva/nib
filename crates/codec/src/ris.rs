use nib_etl::metadata::{
    CanonicalMetadata, Creator, CreatorRole, FieldProvenance, Identifier, IdentifierKind,
};
use std::collections::BTreeMap;

use crate::error::CodecError;
use crate::types::{classify_document_type, empty_canonical_metadata, parse_document_type};

/// Render RIS format for a single CanonicalMetadata record.
pub fn render_ris(meta: &CanonicalMetadata) -> String {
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

    let ty = match doc_type {
        "article" | "data-paper" | "software-paper" | "review" | "book-review" | "editorial"
        | "erratum" | "letter" | "peer-review" | "retraction" => "JOUR",
        "book" => "BOOK",
        "book-chapter" | "reference-entry" => "CHAP",
        "conference-paper" | "conference-abstract" => "CPAPER",
        "dissertation" => "THES",
        "preprint" => "UNPB",
        "dataset" => "DATA",
        "standard" => "STAND",
        "report" => "RPT",
        "software" => "COMP",
        "libguides" => "ELEC",
        _ => "GEN",
    };

    let mut lines = Vec::new();
    lines.push(format!("TY  - {}", ty));
    lines.push(format!("M3  - {}", doc_type));

    // Authors (AU)
    for author in &meta.authors {
        let trimmed = author.trim();
        if !trimmed.is_empty() {
            lines.push(format!("AU  - {}", trimmed));
        }
    }

    // Title (TI)
    if !meta.title.trim().is_empty() {
        lines.push(format!("TI  - {}", meta.title.trim()));
    }

    // Secondary Title / Journal / Book title / Container (JO / T2)
    match doc_type {
        "book-chapter" | "reference-entry" => {
            if let Some(ref bt) = meta.book_title {
                if !bt.trim().is_empty() {
                    lines.push(format!("T2  - {}", bt.trim()));
                }
            } else if let Some(ref j) = meta.journal {
                if !j.trim().is_empty() {
                    lines.push(format!("T2  - {}", j.trim()));
                }
            }
        }
        "conference-paper" | "conference-abstract" => {
            if let Some(ref cn) = meta.conference_name {
                if !cn.trim().is_empty() {
                    lines.push(format!("T2  - {}", cn.trim()));
                }
            } else if let Some(ref j) = meta.journal {
                if !j.trim().is_empty() {
                    lines.push(format!("JO  - {}", j.trim()));
                }
            }
        }
        _ => {
            if let Some(ref j) = meta.journal {
                if !j.trim().is_empty() {
                    lines.push(format!("JO  - {}", j.trim()));
                }
            }
        }
    }

    // Volume (VL)
    if let Some(ref v) = meta.volume {
        if !v.trim().is_empty() {
            lines.push(format!("VL  - {}", v.trim()));
        }
    }

    // Issue (IS)
    if let Some(ref i) = meta.issue {
        if !i.trim().is_empty() {
            lines.push(format!("IS  - {}", i.trim()));
        }
    }

    // Pages (SP / EP)
    if let Some(ref p) = meta.pages {
        let p_trimmed = p.trim();
        if let Some(idx) = p_trimmed.find('-') {
            let start = p_trimmed[..idx].trim();
            let end_raw = &p_trimmed[idx + 1..];
            let end_clean = end_raw.trim_start_matches('-').trim();
            lines.push(format!("SP  - {}", start));
            if !end_clean.is_empty() {
                lines.push(format!("EP  - {}", end_clean));
            }
        } else if !p_trimmed.is_empty() {
            lines.push(format!("SP  - {}", p_trimmed));
        }
    }

    // Year / Date (PY / Y1)
    if let Some(year) = meta.year {
        lines.push(format!("PY  - {}///", year));
    } else if let Some(ref date) = meta.date {
        if !date.trim().is_empty() {
            lines.push(format!("PY  - {}", date.trim()));
        }
    }

    // DOI (DO)
    if let Some(ref doi) = meta.doi {
        if !doi.trim().is_empty() {
            lines.push(format!("DO  - {}", doi.trim()));
        }
    }

    // ISBN / ISSN (SN)
    if let Some(ref isbn) = meta.isbn {
        if !isbn.trim().is_empty() {
            lines.push(format!("SN  - {}", isbn.trim()));
        }
    } else if let Some(ref issn) = meta.issn {
        if !issn.trim().is_empty() {
            lines.push(format!("SN  - {}", issn.trim()));
        }
    }

    // Publisher (PB)
    if let Some(ref publ) = meta.publisher {
        if !publ.trim().is_empty() {
            lines.push(format!("PB  - {}", publ.trim()));
        }
    }

    // URL (UR)
    if let Some(ref url) = meta.url {
        if !url.trim().is_empty() {
            lines.push(format!("UR  - {}", url.trim()));
        }
    } else if let Some(ref pdf) = meta.oa_pdf_url {
        if !pdf.trim().is_empty() {
            lines.push(format!("UR  - {}", pdf.trim()));
        }
    }

    // Abstract (AB)
    if let Some(ref abs) = meta.abstract_text {
        if !abs.trim().is_empty() {
            lines.push(format!("AB  - {}", abs.trim()));
        }
    }

    // Keywords (KW)
    for topic in &meta.topics {
        let trimmed = topic.trim();
        if !trimmed.is_empty() {
            lines.push(format!("KW  - {}", trimmed));
        }
    }

    lines.push("ER  - ".to_string());
    lines.join("\n") + "\n"
}

/// Parse RIS content into a vector of CanonicalMetadata records.
pub fn parse_ris(content: &str) -> Result<Vec<CanonicalMetadata>, CodecError> {
    let mut out = Vec::new();
    let mut current: Option<BTreeMap<String, Vec<String>>> = None;
    let mut last_key = String::new();

    let flush = |current_map: &mut Option<BTreeMap<String, Vec<String>>>,
                 out_vec: &mut Vec<CanonicalMetadata>| {
        if let Some(map) = current_map.take() {
            let first = |keys: &[&str]| -> Option<String> {
                for &k in keys {
                    if let Some(vs) = map.get(k) {
                        if let Some(v) = vs.first() {
                            let trimmed = v.trim();
                            if !trimmed.is_empty() {
                                return Some(trimmed.to_string());
                            }
                        }
                    }
                }
                None
            };

            let title = first(&["TI", "T1", "CT"]).unwrap_or_default();
            if title.trim().is_empty() {
                return;
            }

            let mut meta = empty_canonical_metadata();
            meta.title = title;

            let raw_ty = first(&["TY"]).unwrap_or_default();
            let source_type = if let Some(m3) = first(&["M3", "C1", "U1"]) {
                if let Some(dt) = parse_document_type(&m3) {
                    dt
                } else {
                    source_type_from_ris(&raw_ty)
                }
            } else {
                source_type_from_ris(&raw_ty)
            };
            meta.source_type = Some(source_type.to_string());

            for &k in &["AU", "A1"] {
                if let Some(authors) = map.get(k) {
                    for a in authors {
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
            }

            for &k in &["ED", "A2"] {
                if let Some(editors) = map.get(k) {
                    for e in editors {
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
            }

            if let Some(y) = first(&["PY", "Y1", "DA"]) {
                if y.len() >= 4 {
                    if let Ok(year) = y[..4].parse::<i32>() {
                        meta.year = Some(year);
                    }
                }
            }

            if let Some(doi) = first(&["DO"]) {
                let trimmed = doi.trim();
                if !trimmed.is_empty() {
                    meta.doi = Some(trimmed.to_string());
                    meta.identifiers.push(Identifier {
                        kind: IdentifierKind::Doi,
                        value: trimmed.to_string(),
                    });
                }
            }

            if let Some(sn) = first(&["SN"]) {
                let trimmed = sn.trim();
                if !trimmed.is_empty() {
                    meta.isbn = Some(trimmed.to_string());
                    meta.identifiers.push(Identifier {
                        kind: IdentifierKind::Isbn,
                        value: trimmed.to_string(),
                    });
                }
            }

            if let Some(j) = first(&["JO", "JF", "T2", "JA"]) {
                meta.journal = Some(j);
            }

            if let Some(v) = first(&["VL"]) {
                meta.volume = Some(v);
            }

            if let Some(i) = first(&["IS"]) {
                meta.issue = Some(i);
            }

            let sp = first(&["SP"]);
            let ep = first(&["EP"]);
            if let Some(s) = sp {
                if let Some(e) = ep {
                    meta.pages = Some(format!("{}-{}", s, e));
                } else {
                    meta.pages = Some(s);
                }
            }

            if let Some(pb) = first(&["PB"]) {
                meta.publisher = Some(pb);
            }

            if let Some(ur) = first(&["UR", "L1"]) {
                meta.url = Some(ur);
            }

            if let Some(ab) = first(&["AB", "N2"]) {
                meta.abstract_text = Some(ab);
            }

            if let Some(la) = first(&["LA"]) {
                meta.language = Some(la);
            }

            if let Some(kw_list) = map.get("KW") {
                for kw in kw_list {
                    let trimmed = kw.trim();
                    if !trimmed.is_empty() {
                        meta.topics.push(trimmed.to_string());
                    }
                }
            }

            for field in &[
                "title",
                "authors",
                "year",
                "doi",
                "isbn",
                "journal",
                "volume",
                "issue",
                "pages",
                "publisher",
                "url",
                "abstract_text",
                "topics",
            ] {
                meta.provenance.insert(
                    field.to_string(),
                    FieldProvenance {
                        source: "ris".to_string(),
                        field: field.to_string(),
                    },
                );
            }

            out_vec.push(meta);
        }
    };

    let normalized = content.replace("\r\n", "\n");
    for line in normalized.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let (key, value) = if let Some(idx) = line.find("  - ") {
            (
                line[..idx].trim().to_uppercase(),
                line[idx + 4..].trim().to_string(),
            )
        } else if let Some(idx) = line.find(" - ") {
            (
                line[..idx].trim().to_uppercase(),
                line[idx + 3..].trim().to_string(),
            )
        } else {
            // Continuation line
            if let Some(ref mut map) = current {
                if !last_key.is_empty() {
                    if let Some(values) = map.get_mut(&last_key) {
                        if let Some(last) = values.last_mut() {
                            last.push(' ');
                            last.push_str(trimmed);
                        }
                    }
                }
            }
            continue;
        };

        if key == "TY" {
            if current.is_some() {
                flush(&mut current, &mut out);
            }
            current = Some(BTreeMap::new());
        }

        if current.is_none() {
            current = Some(BTreeMap::new());
        }

        if let Some(ref mut map) = current {
            map.entry(key.clone()).or_default().push(value);
        }
        last_key = key.clone();

        if key == "ER" {
            flush(&mut current, &mut out);
        }
    }

    flush(&mut current, &mut out);

    if out.is_empty() {
        return Err(CodecError::EmptyDocument);
    }

    Ok(out)
}

fn source_type_from_ris(ty: &str) -> &'static str {
    match ty.trim().to_ascii_uppercase().as_str() {
        "JOUR" => "article",
        "BOOK" => "book",
        "CHAP" => "book-chapter",
        "CPAPER" | "CONF" => "conference-paper",
        "THES" => "dissertation",
        "RPT" | "REPORT" => "report",
        "DATA" => "dataset",
        "STAND" => "standard",
        "UNPB" => "preprint",
        "COMP" => "software",
        "ELEC" => "libguides",
        _ => "other",
    }
}
