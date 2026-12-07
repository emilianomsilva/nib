use nib_etl::metadata::{CanonicalMetadata, Identifier, IdentifierKind};

/// Normalize a DOI string.
pub fn normalize_doi(doi: &str) -> String {
    let mut s = doi.trim();
    for prefix in &[
        "https://doi.org/",
        "http://doi.org/",
        "https://dx.doi.org/",
        "http://dx.doi.org/",
        "DOI:",
        "doi:",
    ] {
        if s.starts_with(prefix) {
            s = &s[prefix.len()..];
        }
    }
    s.trim().to_lowercase()
}

/// Normalize an ISBN string to digits + optional 'X'.
pub fn normalize_isbn(isbn: &str) -> String {
    let mut out = String::new();
    for c in isbn.trim().chars() {
        if c.is_ascii_digit() {
            out.push(c);
        } else if c == 'x' || c == 'X' {
            out.push('X');
        }
    }
    out
}

/// Normalize an ISSN string to "1234-5678" format.
pub fn normalize_issn(issn: &str) -> String {
    let mut out = String::new();
    for c in issn.trim().chars() {
        if c.is_ascii_digit() {
            out.push(c);
        } else if c == 'x' || c == 'X' {
            out.push('X');
        }
    }
    if out.len() == 8 {
        format!("{}-{}", &out[..4], &out[4..])
    } else {
        out
    }
}

/// Normalize a PMID string to digits.
pub fn normalize_pmid(pmid: &str) -> String {
    let mut s = pmid.trim();
    if s.starts_with("https://pubmed.ncbi.nlm.nih.gov/") {
        s = &s["https://pubmed.ncbi.nlm.nih.gov/".len()..];
    }
    s = s.trim_end_matches('/');
    s.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// Normalize a PMCID string to "PMC1234567" format.
pub fn normalize_pmcid(pmcid: &str) -> String {
    let mut s = pmcid.trim();
    if s.starts_with("https://www.ncbi.nlm.nih.gov/pmc/articles/") {
        s = &s["https://www.ncbi.nlm.nih.gov/pmc/articles/".len()..];
    }
    s = s.trim_end_matches('/');
    let s_upper = s.to_ascii_uppercase();
    let digits: String = if let Some(stripped) = s_upper.strip_prefix("PMC") {
        stripped.chars().filter(|c| c.is_ascii_digit()).collect()
    } else {
        s_upper.chars().filter(|c| c.is_ascii_digit()).collect()
    };
    if !digits.is_empty() {
        format!("PMC{}", digits)
    } else {
        String::new()
    }
}

/// Normalize an arXiv ID string.
pub fn normalize_arxiv_id(arxiv: &str) -> String {
    let mut s = arxiv.trim();
    for prefix in &[
        "https://arxiv.org/abs/",
        "http://arxiv.org/abs/",
        "arXiv:",
        "arxiv:",
    ] {
        if s.starts_with(prefix) {
            s = &s[prefix.len()..];
        }
    }
    if let Some(idx) = s.rfind('v') {
        if idx > 0 && s[idx + 1..].chars().all(|c| c.is_ascii_digit()) {
            s = &s[..idx];
        }
    }
    s.trim().to_string()
}

/// Normalize language code to ISO 639-1 (2-letter) where possible.
pub fn normalize_language(code: &str) -> Option<String> {
    let t = code.trim().to_lowercase();
    if t.is_empty() {
        return None;
    }
    if t.len() == 2 {
        return Some(t);
    }
    let mapped = match t.as_str() {
        "eng" => "en",
        "fre" | "fra" => "fr",
        "ger" | "deu" => "de",
        "spa" => "es",
        "ita" => "it",
        "por" => "pt",
        "rus" => "ru",
        "jpn" => "ja",
        "chi" | "zho" => "zh",
        "dut" | "nld" => "nl",
        "swe" => "sv",
        "pol" => "pl",
        "kor" => "ko",
        "ara" => "ar",
        "hin" => "hi",
        "tur" => "tr",
        "dan" => "da",
        "nor" => "no",
        "fin" => "fi",
        "gre" | "ell" => "el",
        "heb" => "he",
        "cze" | "ces" => "cs",
        "hun" => "hu",
        "ukr" => "uk",
        _ => &t,
    };
    Some(mapped.to_string())
}

/// PageCountFromRange calculates page count from range string (e.g. "100-109" -> 10, "100-9" -> 10, "45" -> 1).
pub fn page_count_from_range(pages: &str) -> Option<i32> {
    let t = pages.trim();
    if t.is_empty() {
        return None;
    }
    let sep_idx = t.find(['-', '\u{2013}']);
    if let Some(idx) = sep_idx {
        let start_s = t[..idx].trim();
        let end_s = t[idx + 1..].trim();
        if start_s.is_empty() || end_s.is_empty() {
            return None;
        }
        if !start_s.chars().all(|c| c.is_ascii_digit())
            || !end_s.chars().all(|c| c.is_ascii_digit())
        {
            return None;
        }
        let start: u64 = start_s.parse().ok()?;
        let mut end: u64 = end_s.parse().ok()?;

        if end < start && end_s.len() < start_s.len() {
            let prefix = &start_s[..start_s.len() - end_s.len()];
            let full_end_s = format!("{}{}", prefix, end_s);
            if let Ok(full_end) = full_end_s.parse::<u64>() {
                end = full_end;
            }
        }

        if end >= start {
            let count = end - start + 1;
            return Some(count as i32);
        }
        None
    } else if t.chars().all(|c| c.is_ascii_digit()) && !t.is_empty() {
        Some(1)
    } else {
        None
    }
}

/// Normalize provider source type into canonical vocabulary.
pub fn normalize_source_type(raw: &str) -> &'static str {
    let s = raw.trim().to_lowercase();
    match s.as_str() {
        "article" | "journal-article" | "journal" | "journal_article" | "journal articles"
        | "journalarticle" => "article",
        "book" | "books and theses" | "editorship" | "edited-book" | "monograph"
        | "booksection" => "book",
        "book-chapter" | "book_chapter" | "chapter" => "book-chapter",
        "book-review" | "book_review" | "book review" => "book-review",
        "conference-abstract" | "conference_abstract" => "conference-abstract",
        "conference-paper"
        | "conference"
        | "proceedings-article"
        | "proceedings"
        | "conference and workshop papers"
        | "conference_paper"
        | "conferencepaper" => "conference-paper",
        "data-paper" | "data_paper" => "data-paper",
        "dataset" | "dataset_resource" => "dataset",
        "dissertation" | "thesis" | "thesis_dissertation" | "phdthesis" | "mastersthesis" => {
            "dissertation"
        }
        "editorial" => "editorial",
        "erratum" | "correction" => "erratum",
        "letter" => "letter",
        "libguides" | "libguide" | "webpage" | "web-page" | "web_page" | "web_resource" => {
            "libguides"
        }
        "other" | "reference" | "patent" | "patent_resource" => "other",
        "paratext" => "paratext",
        "peer-review" | "peer_review" => "peer-review",
        "preprint" | "preprint_server" | "posted-content" => "preprint",
        "reference-entry" | "reference_entry" | "entry" => "reference-entry",
        "report" | "report_resource" | "techreport" => "report",
        "retraction" => "retraction",
        "review" => "review",
        "software" => "software",
        "software-paper" | "software_paper" => "software-paper",
        "standard" | "standard_resource" => "standard",
        "supplementary-materials" | "supplementary_materials" | "supplement" => {
            "supplementary-materials"
        }
        _ => "other",
    }
}

/// Sync scalar identifier fields (doi, isbn, issn, pmid, pmcid, arxiv_id) into meta.identifiers.
pub fn sync_identifiers(meta: &mut CanonicalMetadata) {
    if let Some(ref doi) = meta.doi {
        let clean = normalize_doi(doi);
        if !clean.is_empty()
            && !meta
                .identifiers
                .iter()
                .any(|id| id.kind == IdentifierKind::Doi && id.value == clean)
        {
            meta.identifiers.push(Identifier {
                kind: IdentifierKind::Doi,
                value: clean,
            });
        }
    }

    if let Some(ref isbn) = meta.isbn {
        let clean = normalize_isbn(isbn);
        if !clean.is_empty()
            && !meta
                .identifiers
                .iter()
                .any(|id| id.kind == IdentifierKind::Isbn && id.value == clean)
        {
            meta.identifiers.push(Identifier {
                kind: IdentifierKind::Isbn,
                value: clean,
            });
        }
    }

    if let Some(ref issn) = meta.issn {
        let clean = normalize_issn(issn);
        if !clean.is_empty()
            && !meta
                .identifiers
                .iter()
                .any(|id| id.kind == IdentifierKind::Issn && id.value == clean)
        {
            meta.identifiers.push(Identifier {
                kind: IdentifierKind::Issn,
                value: clean,
            });
        }
    }

    if let Some(ref pmid) = meta.pmid {
        let clean = normalize_pmid(pmid);
        if !clean.is_empty()
            && !meta
                .identifiers
                .iter()
                .any(|id| id.kind == IdentifierKind::Pmid && id.value == clean)
        {
            meta.identifiers.push(Identifier {
                kind: IdentifierKind::Pmid,
                value: clean,
            });
        }
    }

    if let Some(ref pmcid) = meta.pmcid {
        let clean = normalize_pmcid(pmcid);
        if !clean.is_empty()
            && !meta
                .identifiers
                .iter()
                .any(|id| id.kind == IdentifierKind::Pmcid && id.value == clean)
        {
            meta.identifiers.push(Identifier {
                kind: IdentifierKind::Pmcid,
                value: clean,
            });
        }
    }

    if let Some(ref arxiv) = meta.arxiv_id {
        let clean = normalize_arxiv_id(arxiv);
        if !clean.is_empty()
            && !meta
                .identifiers
                .iter()
                .any(|id| id.kind == IdentifierKind::Arxiv && id.value == clean)
        {
            meta.identifiers.push(Identifier {
                kind: IdentifierKind::Arxiv,
                value: clean,
            });
        }
    }

    meta.identifiers.sort_by(|a, b| {
        let kind_a = format!("{:?}", a.kind);
        let kind_b = format!("{:?}", b.kind);
        if kind_a == kind_b {
            a.value.cmp(&b.value)
        } else {
            kind_a.cmp(&kind_b)
        }
    });
}

/// Clone and normalize a metadata record before enrichment.
pub fn clone_and_normalize(seed: &CanonicalMetadata) -> CanonicalMetadata {
    let mut base = seed.clone();
    if let Some(ref d) = base.doi {
        let clean = normalize_doi(d);
        base.doi = if clean.is_empty() { None } else { Some(clean) };
    }
    if let Some(ref i) = base.isbn {
        let clean = normalize_isbn(i);
        base.isbn = if clean.is_empty() { None } else { Some(clean) };
    }
    if let Some(ref i) = base.issn {
        let clean = normalize_issn(i);
        base.issn = if clean.is_empty() { None } else { Some(clean) };
    }
    if let Some(ref p) = base.pmid {
        let clean = normalize_pmid(p);
        base.pmid = if clean.is_empty() { None } else { Some(clean) };
    }
    if let Some(ref p) = base.pmcid {
        let clean = normalize_pmcid(p);
        base.pmcid = if clean.is_empty() { None } else { Some(clean) };
    }
    if let Some(ref a) = base.arxiv_id {
        let clean = normalize_arxiv_id(a);
        base.arxiv_id = if clean.is_empty() { None } else { Some(clean) };
    }
    if let Some(ref st) = base.source_type {
        base.source_type = Some(normalize_source_type(st).to_string());
    }
    sync_identifiers(&mut base);
    base
}
