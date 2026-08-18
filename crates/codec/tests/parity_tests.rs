use std::fs;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;
use toth_codec::{
    cite_apa, cite_chicago, cite_mla, parse_document, render_bibtex, render_csl_json, render_ris,
};
use toth_etl::metadata::CanonicalMetadata;

#[derive(Debug, Deserialize)]
struct GoldenCase {
    pub name: String,
    pub metadata: CanonicalMetadata,
    pub cite_key: Option<String>,
    pub expected_bibtex: Option<String>,
    pub expected_ris: Option<String>,
    pub expected_csl_json: Option<Value>,
    pub expected_apa: Option<String>,
    pub expected_mla: Option<String>,
    pub expected_chicago: Option<String>,
}

#[test]
fn test_golden_parity_all_files() {
    let golden_dir = Path::new("testdata/golden");
    assert!(
        golden_dir.exists(),
        "golden directory must exist at {:?}",
        golden_dir
    );

    let entries = fs::read_dir(golden_dir).expect("read golden dir");
    let mut tested_count = 0;

    for entry in entries {
        let entry = entry.expect("valid dir entry");
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }

        let content = fs::read_to_string(&path).expect("read golden file");
        let golden: GoldenCase = serde_json::from_str(&content)
            .unwrap_or_else(|e| panic!("failed to deserialize {:?}: {}", path, e));

        println!("Running golden parity test on: {}", golden.name);

        // 1. BibTeX parity
        if let Some(ref exp_bib) = golden.expected_bibtex {
            let actual = render_bibtex(&golden.metadata, golden.cite_key.as_deref());
            assert_eq!(
                actual.trim(),
                exp_bib.trim(),
                "BibTeX parity mismatch for {}",
                golden.name
            );
        }

        // 2. RIS parity
        if let Some(ref exp_ris) = golden.expected_ris {
            let actual = render_ris(&golden.metadata);
            assert_eq!(
                actual.trim(),
                exp_ris.trim(),
                "RIS parity mismatch for {}",
                golden.name
            );
        }

        // 3. CSL-JSON parity
        if let Some(ref exp_csl) = golden.expected_csl_json {
            let actual = render_csl_json(&golden.metadata);
            assert_eq!(
                &actual, exp_csl,
                "CSL-JSON parity mismatch for {}",
                golden.name
            );
        }

        // 4. Citation APA parity
        if let Some(ref exp_apa) = golden.expected_apa {
            let actual = cite_apa(&golden.metadata);
            assert_eq!(
                actual.trim(),
                exp_apa.trim(),
                "APA citation parity mismatch for {}",
                golden.name
            );
        }

        // 5. Citation MLA parity
        if let Some(ref exp_mla) = golden.expected_mla {
            let actual = cite_mla(&golden.metadata);
            assert_eq!(
                actual.trim(),
                exp_mla.trim(),
                "MLA citation parity mismatch for {}",
                golden.name
            );
        }

        // 6. Citation Chicago parity
        if let Some(ref exp_chi) = golden.expected_chicago {
            let actual = cite_chicago(&golden.metadata);
            assert_eq!(
                actual.trim(),
                exp_chi.trim(),
                "Chicago citation parity mismatch for {}",
                golden.name
            );
        }

        // 7. Universal Parser roundtrip tests
        if let Some(ref exp_bib) = golden.expected_bibtex {
            let parsed = parse_document("bibtex", exp_bib).expect("parse bibtex");
            assert!(!parsed.is_empty(), "parsed bibtex was empty");
            assert_eq!(
                parsed[0].title.trim(),
                golden.metadata.title.trim(),
                "parsed bibtex title mismatch for {}",
                golden.name
            );
        }

        if let Some(ref exp_ris) = golden.expected_ris {
            let parsed = parse_document("ris", exp_ris).expect("parse ris");
            assert!(!parsed.is_empty(), "parsed ris was empty");
            assert_eq!(
                parsed[0].title.trim(),
                golden.metadata.title.trim(),
                "parsed ris title mismatch for {}",
                golden.name
            );
        }

        if let Some(ref exp_csl) = golden.expected_csl_json {
            let csl_str = serde_json::to_string(exp_csl).unwrap();
            let parsed = parse_document("csl-json", &csl_str).expect("parse csl-json");
            assert!(!parsed.is_empty(), "parsed csl-json was empty");
            assert_eq!(
                parsed[0].title.trim(),
                golden.metadata.title.trim(),
                "parsed csl-json title mismatch for {}",
                golden.name
            );
        }

        tested_count += 1;
    }

    assert!(
        tested_count >= 15,
        "expected at least 15 golden cases, tested {}",
        tested_count
    );
}

#[test]
fn test_cite_abnt_formatting() {
    use toth_codec::cite_abnt;
    use toth_etl::metadata::CanonicalMetadata;

    let mut meta = CanonicalMetadata {
        schema_version: 1,
        title: "Deterministic reference extraction in distributed systems".to_string(),
        authors: vec![
            "Alice Smith".to_string(),
            "Bob Jones".to_string(),
            "Carlos Silva".to_string(),
        ],
        journal: Some("Journal of Modern Computing".to_string()),
        year: Some(2024),
        doi: Some("10.1234/jmc.2024.001".to_string()),
        volume: Some("15".to_string()),
        issue: Some("2".to_string()),
        pages: Some("45-60".to_string()),
        publisher: Some("Tech Press".to_string()),
        place: Some("São Paulo".to_string()),
        abstract_text: None,
        topics: vec![],
        oa_pdf_url: None,
        source_type: Some("journal-article".to_string()),
        is_retracted: None,
        issn: None,
        isbn: None,
        url: None,
        editors: vec![],
        cited_by_count: None,
        language: None,
        date: None,
        pmid: None,
        pmcid: None,
        arxiv_id: None,
        conference_name: None,
        series: None,
        journal_abbreviation: None,
        number_of_pages: None,
        short_title: None,
        rights: None,
        container_title: None,
        book_title: None,
        edition: None,
        chapter_number: None,
        institution: None,
        report_number: None,
        conference_date: None,
        site_title: None,
        access_date: None,
        creators: vec![],
        identifiers: vec![],
        provenance: std::collections::BTreeMap::new(),
        type_specific: std::collections::BTreeMap::new(),
    };

    let formatted = cite_abnt(&meta);
    assert_eq!(
        formatted,
        "SMITH, Alice; JONES, Bob; SILVA, Carlos. Deterministic reference extraction in distributed systems. Journal of Modern Computing, São Paulo, Tech Press, v. 15, n. 2, p. 45-60, 2024. Disponível em: https://doi.org/10.1234/jmc.2024.001."
    );

    // Test > 3 authors (et al.)
    meta.authors.push("Daniel Lee".to_string());
    let formatted_et_al = cite_abnt(&meta);
    assert_eq!(
        formatted_et_al,
        "SMITH, Alice et al. Deterministic reference extraction in distributed systems. Journal of Modern Computing, São Paulo, Tech Press, v. 15, n. 2, p. 45-60, 2024. Disponível em: https://doi.org/10.1234/jmc.2024.001."
    );
}
