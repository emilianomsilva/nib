use std::collections::BTreeMap;
use toth_etl::metadata::{CanonicalMetadata, FieldProvenance};

use crate::normalize::sync_identifiers;

/// Provider ranks for deterministic precedence. Lower number = higher authority.
pub fn get_provider_rank(name: &str) -> i32 {
    match name.to_ascii_lowercase().as_str() {
        "manual" => 0,
        "openalex" => 1,
        "crossref" => 2,
        "pubmed" => 3,
        "semantic_scholar" | "semanticscholar" => 4,
        "dblp" => 5,
        "extracted" => 5,
        "google_books" | "googlebooks" => 6,
        "open_library" | "openlibrary" => 7,
        _ => 99,
    }
}

pub fn has_higher_authority(provider_a: &str, provider_b: &str) -> bool {
    get_provider_rank(provider_a) < get_provider_rank(provider_b)
}

/// Merge 'other' metadata record into 'base' deterministically according to precedence rules.
pub fn merge_canonical_metadata(
    base: Option<&CanonicalMetadata>,
    other: Option<&CanonicalMetadata>,
    other_provider: &str,
) -> Option<CanonicalMetadata> {
    match (base, other) {
        (None, None) => None,
        (None, Some(o)) => {
            let mut res = o.clone();
            clean_empty_provider_provenance(&mut res);
            Some(res)
        }
        (Some(b), None) => {
            let mut res = b.clone();
            clean_empty_provider_provenance(&mut res);
            Some(res)
        }
        (Some(b), Some(o)) => {
            let mut merged = b.clone();

            // Helper to check if a field can be overwritten by other_provider
            let can_overwrite = |field: &str,
                                 is_base_empty: bool,
                                 prov_map: &BTreeMap<String, FieldProvenance>|
             -> bool {
                if let Some(prov) = prov_map.get(field) {
                    if prov.source == "manual" {
                        return false;
                    }
                    if is_base_empty {
                        return true;
                    }
                    has_higher_authority(other_provider, &prov.source)
                } else {
                    if is_base_empty {
                        return true;
                    }
                    has_higher_authority(other_provider, "extracted")
                }
            };

            // 1. Title
            let title_empty = merged.title.trim().is_empty();
            let other_title = o.title.trim();
            if !other_title.is_empty()
                && (title_empty || can_overwrite("title", false, &merged.provenance))
            {
                merged.title = other_title.to_string();
                merged.provenance.insert(
                    "title".to_string(),
                    FieldProvenance {
                        source: other_provider.to_string(),
                        field: "title".to_string(),
                    },
                );
            }

            // 2. Authors
            if !o.authors.is_empty()
                && can_overwrite("authors", merged.authors.is_empty(), &merged.provenance)
            {
                merged.authors = o.authors.clone();
                merged.provenance.insert(
                    "authors".to_string(),
                    FieldProvenance {
                        source: other_provider.to_string(),
                        field: "authors".to_string(),
                    },
                );
            }

            // 3. Editors
            if !o.editors.is_empty()
                && can_overwrite("editors", merged.editors.is_empty(), &merged.provenance)
            {
                merged.editors = o.editors.clone();
                merged.provenance.insert(
                    "editors".to_string(),
                    FieldProvenance {
                        source: other_provider.to_string(),
                        field: "editors".to_string(),
                    },
                );
            }

            // 4. Creators
            if !o.creators.is_empty()
                && can_overwrite("creators", merged.creators.is_empty(), &merged.provenance)
            {
                merged.creators = o.creators.clone();
                merged.provenance.insert(
                    "creators".to_string(),
                    FieldProvenance {
                        source: other_provider.to_string(),
                        field: "creators".to_string(),
                    },
                );
            }

            // 5. Scalar string helper
            let mut merge_str =
                |field: &'static str, base_val: &mut Option<String>, other_val: &Option<String>| {
                    if let Some(ref val) = other_val {
                        let trimmed = val.trim();
                        if !trimmed.is_empty() {
                            let is_empty = base_val.as_ref().is_none_or(|s| s.trim().is_empty());
                            if can_overwrite(field, is_empty, &merged.provenance) {
                                *base_val = Some(trimmed.to_string());
                                merged.provenance.insert(
                                    field.to_string(),
                                    FieldProvenance {
                                        source: other_provider.to_string(),
                                        field: field.to_string(),
                                    },
                                );
                            }
                        }
                    }
                };

            merge_str("journal", &mut merged.journal, &o.journal);
            merge_str("doi", &mut merged.doi, &o.doi);
            merge_str("oa_pdf_url", &mut merged.oa_pdf_url, &o.oa_pdf_url);
            merge_str("source_type", &mut merged.source_type, &o.source_type);
            merge_str("volume", &mut merged.volume, &o.volume);
            merge_str("issue", &mut merged.issue, &o.issue);
            merge_str("pages", &mut merged.pages, &o.pages);
            merge_str("publisher", &mut merged.publisher, &o.publisher);
            merge_str("issn", &mut merged.issn, &o.issn);
            merge_str("isbn", &mut merged.isbn, &o.isbn);
            merge_str("url", &mut merged.url, &o.url);
            merge_str("language", &mut merged.language, &o.language);
            merge_str("pmid", &mut merged.pmid, &o.pmid);
            merge_str("pmcid", &mut merged.pmcid, &o.pmcid);
            merge_str("arxiv_id", &mut merged.arxiv_id, &o.arxiv_id);
            merge_str(
                "conference_name",
                &mut merged.conference_name,
                &o.conference_name,
            );
            merge_str("series", &mut merged.series, &o.series);
            merge_str("place", &mut merged.place, &o.place);
            merge_str(
                "journal_abbreviation",
                &mut merged.journal_abbreviation,
                &o.journal_abbreviation,
            );
            merge_str("short_title", &mut merged.short_title, &o.short_title);
            merge_str("rights", &mut merged.rights, &o.rights);
            merge_str(
                "container_title",
                &mut merged.container_title,
                &o.container_title,
            );
            merge_str("book_title", &mut merged.book_title, &o.book_title);
            merge_str("edition", &mut merged.edition, &o.edition);
            merge_str(
                "chapter_number",
                &mut merged.chapter_number,
                &o.chapter_number,
            );
            merge_str("institution", &mut merged.institution, &o.institution);
            merge_str("report_number", &mut merged.report_number, &o.report_number);
            merge_str(
                "conference_date",
                &mut merged.conference_date,
                &o.conference_date,
            );
            merge_str("site_title", &mut merged.site_title, &o.site_title);
            merge_str("access_date", &mut merged.access_date, &o.access_date);

            // Year
            if let Some(y) = o.year {
                if can_overwrite("year", merged.year.is_none(), &merged.provenance) {
                    merged.year = Some(y);
                    merged.provenance.insert(
                        "year".to_string(),
                        FieldProvenance {
                            source: other_provider.to_string(),
                            field: "year".to_string(),
                        },
                    );
                }
            }

            // IsRetracted
            if let Some(ret) = o.is_retracted {
                if can_overwrite(
                    "is_retracted",
                    merged.is_retracted.is_none(),
                    &merged.provenance,
                ) {
                    merged.is_retracted = Some(ret);
                    merged.provenance.insert(
                        "is_retracted".to_string(),
                        FieldProvenance {
                            source: other_provider.to_string(),
                            field: "is_retracted".to_string(),
                        },
                    );
                }
            }

            // NumberOfPages
            if let Some(np) = o.number_of_pages {
                if can_overwrite(
                    "number_of_pages",
                    merged.number_of_pages.is_none(),
                    &merged.provenance,
                ) {
                    merged.number_of_pages = Some(np);
                    merged.provenance.insert(
                        "number_of_pages".to_string(),
                        FieldProvenance {
                            source: other_provider.to_string(),
                            field: "number_of_pages".to_string(),
                        },
                    );
                }
            }

            // Abstract text: prefer longer abstract if authority allows or if empty
            if let Some(ref other_abs) = o.abstract_text {
                let trimmed = other_abs.trim();
                if !trimmed.is_empty() {
                    let base_empty = merged
                        .abstract_text
                        .as_ref()
                        .is_none_or(|s| s.trim().is_empty());
                    if base_empty && can_overwrite("abstract_text", true, &merged.provenance) {
                        merged.abstract_text = Some(trimmed.to_string());
                        merged.provenance.insert(
                            "abstract_text".to_string(),
                            FieldProvenance {
                                source: other_provider.to_string(),
                                field: "abstract_text".to_string(),
                            },
                        );
                    } else {
                        let prov_source = merged
                            .provenance
                            .get("abstract_text")
                            .map(|p| p.source.as_str())
                            .unwrap_or("");
                        let same_rank_longer = !prov_source.is_empty()
                            && get_provider_rank(other_provider) == get_provider_rank(prov_source)
                            && trimmed.len() > merged.abstract_text.as_ref().map_or(0, |s| s.len());
                        if can_overwrite("abstract_text", false, &merged.provenance)
                            || same_rank_longer
                        {
                            merged.abstract_text = Some(trimmed.to_string());
                            merged.provenance.insert(
                                "abstract_text".to_string(),
                                FieldProvenance {
                                    source: other_provider.to_string(),
                                    field: "abstract_text".to_string(),
                                },
                            );
                        }
                    }
                }
            }

            // Date: prefer longer date string (e.g. YYYY-MM-DD over YYYY)
            if let Some(ref other_date) = o.date {
                let trimmed = other_date.trim();
                if !trimmed.is_empty() {
                    let base_empty = merged.date.as_ref().is_none_or(|s| s.trim().is_empty());
                    if base_empty && can_overwrite("date", true, &merged.provenance) {
                        merged.date = Some(trimmed.to_string());
                        merged.provenance.insert(
                            "date".to_string(),
                            FieldProvenance {
                                source: other_provider.to_string(),
                                field: "date".to_string(),
                            },
                        );
                    } else {
                        let prov_source = merged
                            .provenance
                            .get("date")
                            .map(|p| p.source.as_str())
                            .unwrap_or("");
                        let same_rank_longer = !prov_source.is_empty()
                            && get_provider_rank(other_provider) == get_provider_rank(prov_source)
                            && trimmed.len() > merged.date.as_ref().map_or(0, |s| s.len());
                        if can_overwrite("date", false, &merged.provenance) || same_rank_longer {
                            merged.date = Some(trimmed.to_string());
                            merged.provenance.insert(
                                "date".to_string(),
                                FieldProvenance {
                                    source: other_provider.to_string(),
                                    field: "date".to_string(),
                                },
                            );
                        }
                    }
                }
            }

            // CitedByCount
            if let Some(c) = o.cited_by_count {
                if can_overwrite(
                    "cited_by_count",
                    merged.cited_by_count.is_none(),
                    &merged.provenance,
                ) {
                    merged.cited_by_count = Some(c);
                    merged.provenance.insert(
                        "cited_by_count".to_string(),
                        FieldProvenance {
                            source: other_provider.to_string(),
                            field: "cited_by_count".to_string(),
                        },
                    );
                }
            }

            // Topics union (deduped)
            for t in &o.topics {
                let trimmed = t.trim();
                if !trimmed.is_empty() && !merged.topics.iter().any(|existing| existing == trimmed)
                {
                    merged.topics.push(trimmed.to_string());
                }
            }

            // Identifiers union (deduped by kind)
            for id in &o.identifiers {
                if !merged
                    .identifiers
                    .iter()
                    .any(|existing| existing.kind == id.kind)
                {
                    merged.identifiers.push(id.clone());
                }
            }

            sync_identifiers(&mut merged);

            // Copy other non-conflicting provenance
            for (k, v) in &o.provenance {
                if !merged.provenance.contains_key(k) {
                    merged.provenance.insert(k.clone(), v.clone());
                }
            }

            // TypeSpecific union
            for (k, v) in &o.type_specific {
                if !merged.type_specific.contains_key(k) {
                    merged.type_specific.insert(k.clone(), v.clone());
                }
            }

            clean_empty_provider_provenance(&mut merged);
            Some(merged)
        }
    }
}

fn clean_empty_provider_provenance(meta: &mut CanonicalMetadata) {
    let mut to_remove = Vec::new();
    for (k, prov) in &meta.provenance {
        if prov.source == "manual" {
            continue;
        }
        let is_empty = match k.as_str() {
            "title" => meta.title.trim().is_empty(),
            "authors" => meta.authors.is_empty(),
            "editors" => meta.editors.is_empty(),
            "creators" => meta.creators.is_empty(),
            "journal" => meta.journal.as_ref().is_none_or(|s| s.trim().is_empty()),
            "doi" => meta.doi.as_ref().is_none_or(|s| s.trim().is_empty()),
            "oa_pdf_url" => meta.oa_pdf_url.as_ref().is_none_or(|s| s.trim().is_empty()),
            "source_type" => meta
                .source_type
                .as_ref()
                .is_none_or(|s| s.trim().is_empty()),
            "volume" => meta.volume.as_ref().is_none_or(|s| s.trim().is_empty()),
            "issue" => meta.issue.as_ref().is_none_or(|s| s.trim().is_empty()),
            "pages" => meta.pages.as_ref().is_none_or(|s| s.trim().is_empty()),
            "publisher" => meta.publisher.as_ref().is_none_or(|s| s.trim().is_empty()),
            "issn" => meta.issn.as_ref().is_none_or(|s| s.trim().is_empty()),
            "isbn" => meta.isbn.as_ref().is_none_or(|s| s.trim().is_empty()),
            "url" => meta.url.as_ref().is_none_or(|s| s.trim().is_empty()),
            "language" => meta.language.as_ref().is_none_or(|s| s.trim().is_empty()),
            "pmid" => meta.pmid.as_ref().is_none_or(|s| s.trim().is_empty()),
            "pmcid" => meta.pmcid.as_ref().is_none_or(|s| s.trim().is_empty()),
            "arxiv_id" => meta.arxiv_id.as_ref().is_none_or(|s| s.trim().is_empty()),
            "year" => meta.year.is_none(),
            "abstract_text" => meta
                .abstract_text
                .as_ref()
                .is_none_or(|s| s.trim().is_empty()),
            "date" => meta.date.as_ref().is_none_or(|s| s.trim().is_empty()),
            "cited_by_count" => meta.cited_by_count.is_none(),
            "topics" => meta.topics.is_empty(),
            _ => false,
        };
        if is_empty {
            to_remove.push(k.clone());
        }
    }
    for k in to_remove {
        meta.provenance.remove(&k);
    }
}
