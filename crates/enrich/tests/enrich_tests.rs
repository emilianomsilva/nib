use nib_enrich::engine::{plausible_title_match, redact_trace_url, supported_providers};
use nib_enrich::providers::dto::{
    parse_crossref_dto, parse_dblp_dto, parse_google_books_dto, parse_open_library_dto,
    parse_openalex_dto, parse_pubmed_xml, parse_semantic_scholar_dto,
    reconstruct_openalex_abstract, CrossRefResponse, DblpHitDTO, GoogleBooksVolumeInfoDTO,
    OpenAlexWorkDTO, OpenLibraryBookDTO, S2PaperDTO,
};
use nib_enrich::{
    calculate_backoff, get_provider_rank, has_higher_authority, merge_canonical_metadata,
    normalize_arxiv_id, normalize_doi, normalize_isbn, normalize_issn, normalize_language,
    normalize_pmcid, normalize_pmid, normalize_source_type, page_count_from_range, CircuitBreaker,
    DiskCache, TokenBucket,
};
use nib_etl::metadata::{validate_against_v1_schema, CanonicalMetadata, FieldProvenance};
use std::collections::BTreeMap;
use std::time::Duration;

// ---------------------------------------------------------------------------
// 1. Fixture-based parser tests for all 7 providers
// ---------------------------------------------------------------------------

const OPENALEX_FIXTURE: &str = include_str!("../testdata/fixtures/openalex.json");
const CROSSREF_FIXTURE: &str = include_str!("../testdata/fixtures/crossref.json");
const PUBMED_FIXTURE: &str = include_str!("../testdata/fixtures/pubmed.xml");
const SEMANTIC_SCHOLAR_FIXTURE: &str = include_str!("../testdata/fixtures/semantic_scholar.json");
const DBLP_FIXTURE: &str = include_str!("../testdata/fixtures/dblp.json");
const GOOGLE_BOOKS_FIXTURE: &str = include_str!("../testdata/fixtures/google_books.json");
const OPEN_LIBRARY_FIXTURE: &str = include_str!("../testdata/fixtures/open_library.json");

fn validate_metadata_schema(meta: &CanonicalMetadata) {
    let json_val = serde_json::to_value(meta).expect("failed to serialize metadata");
    if let Err(err) = validate_against_v1_schema(&json_val) {
        panic!(
            "schema validation failed: {}\nJSON: {}",
            err,
            serde_json::to_string_pretty(&json_val).unwrap()
        );
    }
}

#[test]
fn test_parse_openalex_fixture() {
    let dto: OpenAlexWorkDTO =
        serde_json::from_str(OPENALEX_FIXTURE).expect("failed to deserialize openalex fixture");
    let meta = parse_openalex_dto(&dto).expect("failed to parse openalex DTO");

    assert_eq!(meta.title, "Attention Is All You Need");
    assert_eq!(meta.year, Some(2017));
    assert_eq!(meta.date, Some("2017-06-12".to_string()));
    assert_eq!(meta.doi, Some("10.48550/arxiv.1706.03762".to_string()));
    assert_eq!(meta.authors, vec!["Ashish Vaswani", "Noam Shazeer"]);
    assert_eq!(meta.pmid, Some("12345678".to_string()));
    assert_eq!(meta.pmcid, Some("PMC8765432".to_string()));
    assert_eq!(
        meta.journal,
        Some("Advances in Neural Information Processing Systems".to_string())
    );
    assert_eq!(meta.volume, Some("30".to_string()));
    assert_eq!(meta.issue, Some("1".to_string()));
    assert_eq!(meta.pages, Some("5998-6008".to_string()));
    assert_eq!(meta.issn, Some("1049-5258".to_string()));
    assert_eq!(
        meta.oa_pdf_url,
        Some("https://arxiv.org/pdf/1706.03762.pdf".to_string())
    );
    assert_eq!(meta.cited_by_count, Some(120000));
    assert_eq!(meta.language, Some("en".to_string()));
    assert_eq!(
        meta.abstract_text,
        Some("The dominant sequence transduction models are based on complex recurrent neural networks.".to_string())
    );
    assert_eq!(
        meta.topics,
        vec!["Machine Learning", "Artificial Intelligence"]
    );
    assert_eq!(meta.source_type, Some("article".to_string()));
    assert_eq!(meta.source_type_raw, Some("journal-article".to_string()));

    validate_metadata_schema(&meta);
}

#[test]
fn test_parse_crossref_fixture() {
    let resp: CrossRefResponse =
        serde_json::from_str(CROSSREF_FIXTURE).expect("failed to deserialize crossref fixture");
    let dto = resp.message.expect("missing crossref message");
    let meta = parse_crossref_dto(&dto).expect("failed to parse crossref DTO");

    assert_eq!(meta.title, "Deep Residual Learning for Image Recognition");
    assert_eq!(meta.authors, vec!["Kaiming He", "Xiangyu Zhang"]);
    assert_eq!(
        meta.journal,
        Some("2016 IEEE Conference on Computer Vision and Pattern Recognition (CVPR)".to_string())
    );
    assert_eq!(meta.year, Some(2016));
    assert_eq!(meta.doi, Some("10.1109/cvpr.2016.90".to_string()));
    assert_eq!(
        meta.abstract_text,
        Some("<p>Deeper neural networks are more difficult to train.</p>".to_string())
    );
    assert_eq!(meta.volume, Some("1".to_string()));
    assert_eq!(meta.issue, Some("1".to_string()));
    assert_eq!(meta.pages, Some("770-778".to_string()));
    assert_eq!(meta.publisher, Some("IEEE".to_string()));
    assert_eq!(meta.issn, Some("1063-6919".to_string()));
    assert_eq!(meta.isbn, Some("9781467388511".to_string()));
    assert_eq!(meta.cited_by_count, Some(150000));
    assert_eq!(meta.language, Some("en".to_string()));

    validate_metadata_schema(&meta);
}

#[test]
fn test_parse_pubmed_fixture() {
    let items = parse_pubmed_xml(PUBMED_FIXTURE).expect("failed to parse pubmed XML");
    assert_eq!(items.len(), 1);
    let meta = &items[0];

    assert_eq!(
        meta.title,
        "A Genome-wide Association Study of Human Longevity"
    );
    assert_eq!(meta.authors, vec!["John Smith", "Jane Doe"]);
    assert_eq!(
        meta.journal,
        Some("Journal of Biological Research".to_string())
    );
    assert_eq!(meta.journal_abbreviation, Some("J Biol Res".to_string()));
    assert_eq!(meta.year, Some(2024));
    assert_eq!(meta.date, Some("2024-03-15".to_string()));
    assert_eq!(meta.volume, Some("42".to_string()));
    assert_eq!(meta.issue, Some("3".to_string()));
    assert_eq!(meta.pages, Some("100-109".to_string()));
    assert_eq!(meta.number_of_pages, Some(10));
    assert_eq!(meta.issn, Some("1234-5678".to_string()));
    assert_eq!(meta.pmid, Some("38123456".to_string()));
    assert_eq!(meta.doi, Some("10.1038/s41588-024-00001-x".to_string()));
    assert_eq!(meta.pmcid, Some("PMC1234567".to_string()));
    assert_eq!(meta.arxiv_id, Some("2403.12345".to_string()));
    assert_eq!(meta.language, Some("en".to_string()));
    assert_eq!(
        meta.abstract_text,
        Some(
            "Human longevity is a complex trait influenced by genetic and environmental factors."
                .to_string()
        )
    );
    assert_eq!(meta.source_type, Some("article".to_string()));
    assert_eq!(meta.source_type_raw, Some("Journal Article".to_string()));

    validate_metadata_schema(meta);
}

#[test]
fn test_parse_semantic_scholar_fixture() {
    let dto: S2PaperDTO = serde_json::from_str(SEMANTIC_SCHOLAR_FIXTURE)
        .expect("failed to deserialize semantic scholar fixture");
    let meta = parse_semantic_scholar_dto(&dto).expect("failed to parse semantic scholar DTO");

    assert_eq!(
        meta.title,
        "BERT: Pre-training of Deep Bidirectional Transformers for Language Understanding"
    );
    assert_eq!(meta.authors, vec!["Jacob Devlin", "Ming-Wei Chang"]);
    assert_eq!(meta.year, Some(2019));
    assert_eq!(meta.date, Some("2019-06-02".to_string()));
    assert_eq!(meta.doi, Some("10.18653/v1/n19-1423".to_string()));
    assert_eq!(meta.pmid, Some("31000000".to_string()));
    assert_eq!(meta.pmcid, Some("PMC9999999".to_string()));
    assert_eq!(meta.arxiv_id, Some("1810.04805".to_string()));
    assert_eq!(
        meta.journal,
        Some("Proceedings of the 2019 Conference of the North American Chapter of the Association for Computational Linguistics".to_string())
    );
    assert_eq!(meta.volume, Some("1".to_string()));
    assert_eq!(meta.issue, Some("1".to_string()));
    assert_eq!(meta.pages, Some("4171-4186".to_string()));
    assert_eq!(meta.number_of_pages, Some(16));
    assert_eq!(
        meta.oa_pdf_url,
        Some("https://aclanthology.org/N19-1423.pdf".to_string())
    );
    assert_eq!(meta.topics, vec!["Computer Science", "Linguistics"]);
    assert_eq!(meta.cited_by_count, Some(90000));
    assert_eq!(meta.source_type, Some("conference-paper".to_string()));

    validate_metadata_schema(&meta);
}

#[test]
fn test_parse_dblp_fixture() {
    let dto: DblpHitDTO =
        serde_json::from_str(DBLP_FIXTURE).expect("failed to deserialize dblp fixture");
    let meta = parse_dblp_dto(&dto).expect("failed to parse dblp DTO");

    assert_eq!(
        meta.title,
        "MapReduce: Simplified Data Processing on Large Clusters"
    );
    assert_eq!(meta.authors, vec!["Jeffrey Dean", "Sanjay Ghemawat"]);
    assert_eq!(meta.year, Some(2004));
    assert_eq!(meta.journal, Some("OSDI".to_string()));
    assert_eq!(meta.source_type, Some("conference-paper".to_string()));
    assert_eq!(meta.doi, Some("10.1145/1327452.1327492".to_string()));
    assert_eq!(meta.isbn, Some("158113861X".to_string()));
    assert_eq!(meta.pages, Some("137-150".to_string()));
    assert_eq!(meta.number_of_pages, Some(14));
    assert_eq!(meta.publisher, Some("USENIX Association".to_string()));

    validate_metadata_schema(&meta);
}

#[test]
fn test_parse_google_books_fixture() {
    #[derive(serde::Deserialize)]
    struct GbWrapper {
        items: Vec<GbItem>,
    }
    #[derive(serde::Deserialize)]
    struct GbItem {
        #[serde(rename = "volumeInfo")]
        volume_info: GoogleBooksVolumeInfoDTO,
    }
    let wrapper: GbWrapper = serde_json::from_str(GOOGLE_BOOKS_FIXTURE)
        .expect("failed to deserialize google books fixture");
    let meta = parse_google_books_dto(&wrapper.items[0].volume_info)
        .expect("failed to parse google books DTO");

    assert_eq!(
        meta.title,
        "Designing Data-Intensive Applications: The Big Ideas Behind Reliable, Scalable, and Maintainable Systems"
    );
    assert_eq!(meta.authors, vec!["Martin Kleppmann"]);
    assert_eq!(meta.publisher, Some("O'Reilly Media".to_string()));
    assert_eq!(meta.date, Some("2017-03-16".to_string()));
    assert_eq!(meta.year, Some(2017));
    assert_eq!(meta.number_of_pages, Some(616));
    assert_eq!(meta.language, Some("en".to_string()));
    assert_eq!(meta.topics, vec!["Computers / Data Processing"]);
    assert_eq!(meta.isbn, Some("9781449373320".to_string()));
    assert_eq!(meta.source_type, Some("book".to_string()));

    validate_metadata_schema(&meta);
}

#[test]
fn test_parse_open_library_fixture() {
    let dto: OpenLibraryBookDTO = serde_json::from_str(OPEN_LIBRARY_FIXTURE)
        .expect("failed to deserialize open library fixture");
    let meta = parse_open_library_dto(&dto).expect("failed to parse open library DTO");

    assert_eq!(
        meta.title,
        "Structure and Interpretation of Computer Programs"
    );
    assert_eq!(meta.authors, vec!["Harold Abelson", "Gerald Jay Sussman"]);
    assert_eq!(meta.publisher, Some("MIT Press".to_string()));
    assert_eq!(meta.year, Some(1996));
    assert_eq!(meta.number_of_pages, Some(657));
    assert_eq!(meta.topics, vec!["Computer programming", "LISP"]);
    assert_eq!(meta.isbn, Some("9780262011532".to_string()));
    assert_eq!(meta.source_type, Some("book".to_string()));

    validate_metadata_schema(&meta);
}

// ---------------------------------------------------------------------------
// 2. Precedence and Merge Tests
// ---------------------------------------------------------------------------

#[test]
fn test_precedence_and_authority() {
    assert_eq!(get_provider_rank("manual"), 0);
    assert_eq!(get_provider_rank("openalex"), 1);
    assert_eq!(get_provider_rank("crossref"), 2);
    assert_eq!(get_provider_rank("pubmed"), 3);
    assert_eq!(get_provider_rank("semantic_scholar"), 4);
    assert_eq!(get_provider_rank("dblp"), 5);
    assert_eq!(get_provider_rank("extracted"), 5);
    assert_eq!(get_provider_rank("google_books"), 6);
    assert_eq!(get_provider_rank("open_library"), 7);

    assert!(has_higher_authority("openalex", "extracted"));
    assert!(has_higher_authority("crossref", "google_books"));
    assert!(has_higher_authority("pubmed", "semantic_scholar"));
    assert!(!has_higher_authority("open_library", "extracted"));
    assert!(!has_higher_authority("google_books", "openalex"));
}

#[test]
fn test_merge_table_rules() {
    let mut base = nib_codec::empty_canonical_metadata();
    base.title = "Base Title".to_string();
    base.year = Some(2020);
    base.authors = vec!["Author Base".to_string()];
    base.topics = vec!["Topic A".to_string()];
    base.provenance.insert(
        "title".to_string(),
        FieldProvenance {
            source: "extracted".to_string(),
            field: "title".to_string(),
        },
    );

    // Lower authority (google_books rank 6) cannot overwrite extracted title
    let mut gb = nib_codec::empty_canonical_metadata();
    gb.title = "GB Title".to_string();
    gb.year = Some(2021);
    gb.topics = vec!["Topic B".to_string()];

    let merged1 = merge_canonical_metadata(Some(&base), Some(&gb), "google_books").unwrap();
    assert_eq!(merged1.title, "Base Title");

    // Higher authority (openalex rank 1) overrides extracted title
    let mut oa = nib_codec::empty_canonical_metadata();
    oa.title = "OpenAlex Title".to_string();
    oa.year = Some(2022);
    oa.topics = vec!["Topic C".to_string()];

    let merged2 = merge_canonical_metadata(Some(&merged1), Some(&oa), "openalex").unwrap();
    assert_eq!(merged2.title, "OpenAlex Title");
    assert_eq!(merged2.provenance.get("title").unwrap().source, "openalex");

    // Manual edits are protected against all providers
    let mut manual = merged2.clone();
    manual.title = "Manual Title".to_string();
    manual.provenance.insert(
        "title".to_string(),
        FieldProvenance {
            source: "manual".to_string(),
            field: "title".to_string(),
        },
    );

    let merged3 = merge_canonical_metadata(Some(&manual), Some(&oa), "openalex").unwrap();
    assert_eq!(merged3.title, "Manual Title");
    assert_eq!(merged3.provenance.get("title").unwrap().source, "manual");

    // Topics union
    assert_eq!(merged3.topics.len(), 3);
    assert!(merged3.topics.contains(&"Topic A".to_string()));
    assert!(merged3.topics.contains(&"Topic B".to_string()));
    assert!(merged3.topics.contains(&"Topic C".to_string()));

    // Deterministic repeats
    let r1 = merge_canonical_metadata(Some(&base), Some(&oa), "openalex").unwrap();
    let r2 = merge_canonical_metadata(Some(&base), Some(&oa), "openalex").unwrap();
    assert_eq!(r1, r2);

    validate_metadata_schema(&merged3);
}

#[test]
fn test_fallback_does_not_replace_canonical_openalex_abstract() {
    let canonical_abstract = "OpenAlex abstract".to_string();
    let fallback_abstract =
        "A much longer Crossref abstract that must not replace canonical OpenAlex".to_string();

    let mut base = nib_codec::empty_canonical_metadata();
    base.title = "Canonical title".to_string();
    base.abstract_text = Some(canonical_abstract.clone());
    base.provenance.insert(
        "abstract_text".to_string(),
        FieldProvenance {
            source: "openalex".to_string(),
            field: "abstract_text".to_string(),
        },
    );

    let mut other = nib_codec::empty_canonical_metadata();
    other.title = "Fallback title".to_string();
    other.abstract_text = Some(fallback_abstract);

    let merged = merge_canonical_metadata(Some(&base), Some(&other), "crossref").unwrap();
    assert_eq!(merged.abstract_text, Some(canonical_abstract));
    assert_eq!(
        merged.provenance.get("abstract_text").unwrap().source,
        "openalex"
    );
}

// ---------------------------------------------------------------------------
// 3. Normalization Tests
// ---------------------------------------------------------------------------

#[test]
fn test_identifier_normalizations() {
    assert_eq!(
        normalize_doi(" https://doi.org/10.1234/TEST "),
        "10.1234/test"
    );
    assert_eq!(
        normalize_doi("http://dx.doi.org/10.1000/182"),
        "10.1000/182"
    );
    assert_eq!(normalize_doi("DOI:10.1000/182"), "10.1000/182");

    assert_eq!(normalize_isbn("978-3-16-148410-0"), "9783161484100");
    assert_eq!(normalize_isbn("0-19-852663-x"), "019852663X");

    assert_eq!(normalize_issn("1234567x"), "1234-567X");
    assert_eq!(normalize_issn("1234-5678"), "1234-5678");

    assert_eq!(
        normalize_pmid("https://pubmed.ncbi.nlm.nih.gov/38123456/"),
        "38123456"
    );
    assert_eq!(normalize_pmcid("1234567"), "PMC1234567");
    assert_eq!(
        normalize_pmcid("https://www.ncbi.nlm.nih.gov/pmc/articles/PMC1234567/"),
        "PMC1234567"
    );

    assert_eq!(normalize_arxiv_id("arxiv:2401.00001v2"), "2401.00001");
    assert_eq!(
        normalize_arxiv_id("https://arxiv.org/abs/2305.12345v2"),
        "2305.12345"
    );

    assert_eq!(normalize_language("eng"), Some("en".to_string()));
    assert_eq!(normalize_language("fre"), Some("fr".to_string()));
    assert_eq!(normalize_language("es"), Some("es".to_string()));

    assert_eq!(page_count_from_range("100-109"), Some(10));
    assert_eq!(page_count_from_range("100-9"), Some(10));
    assert_eq!(page_count_from_range("45"), Some(1));
    assert_eq!(page_count_from_range("invalid"), None);

    assert_eq!(
        normalize_source_type("Conference and Workshop Papers"),
        "conference-paper"
    );
    assert_eq!(normalize_source_type("Journal Articles"), "article");
    assert_eq!(normalize_source_type("Books and Theses"), "book");
}

// ---------------------------------------------------------------------------
// 4. Cache Tests
// ---------------------------------------------------------------------------

#[test]
fn test_disk_cache_key_generation() {
    let cache = DiskCache::new_in_memory();
    let url1 = "https://api.openalex.org/works/doi:10.1000/182";
    let url2 = "https://api.openalex.org/works/doi:10.1000/182";
    let url3 = "https://api.openalex.org/works/doi:10.1000/other";

    let key1 = cache.key(url1);
    let key2 = cache.key(url2);
    let key3 = cache.key(url3);

    assert_eq!(key1.len(), 64);
    assert_eq!(key1, key2);
    assert_ne!(key1, key3);
}

#[test]
fn test_cache_in_memory_and_negative_caching() {
    let cache = DiskCache::new_in_memory();
    let url = "https://api.example.com/item/1";

    assert!(cache.get(url).is_none());

    // 200 Success
    cache.put(url, r#"{"title": "Found"}"#, 200);
    let item = cache.get(url).expect("expected cache hit");
    assert_eq!(item.status, 200);
    assert_eq!(item.body, r#"{"title": "Found"}"#);

    // 404 Negative Cache
    let not_found_url = "https://api.example.com/item/404";
    cache.put(not_found_url, "", 404);
    let item404 = cache
        .get(not_found_url)
        .expect("expected negative cache hit");
    assert_eq!(item404.status, 404);
    assert_eq!(item404.body, "");

    // 500 should NOT be cached
    let error_url = "https://api.example.com/item/500";
    cache.put(error_url, "Server Error", 500);
    assert!(cache.get(error_url).is_none());
}

#[test]
fn test_cache_disk_persistence() {
    let temp_dir = tempfile::tempdir().expect("failed to create temp dir");
    let cache = DiskCache::new(Some(temp_dir.path().to_path_buf()));
    let url = "https://api.example.com/disk/item";

    assert!(cache.get(url).is_none());

    cache.put(url, r#"{"disk": true}"#, 200);

    let cached = cache.get(url).expect("expected disk cache hit");
    assert_eq!(cached.status, 200);
    assert_eq!(cached.body, r#"{"disk": true}"#);

    // Verify key file exists on disk
    let key = cache.key(url);
    let file_path = temp_dir.path().join("api").join(format!("{}.json", key));
    assert!(file_path.exists());
}

// ---------------------------------------------------------------------------
// 5. Resilience, Rate Limiter, and Utility Tests
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_token_bucket_acquire() {
    let tb = TokenBucket::new(100.0);
    tb.acquire().await;
}

#[test]
fn test_circuit_breaker() {
    let cb = CircuitBreaker::new(3, Duration::from_secs(60));
    assert!(cb.allow());

    cb.record_429();
    assert!(cb.allow());
    cb.record_429();
    assert!(cb.allow());

    // 3rd 429 trips breaker
    cb.record_429();
    assert!(!cb.allow());

    // Success resets
    cb.record_success();
    assert!(cb.allow());
}

#[test]
fn test_backoff_calculation() {
    let b1 = calculate_backoff(1, Some("86400"));
    assert_eq!(b1, Duration::from_secs(5)); // Capped at max 5s

    let b2 = calculate_backoff(2, None);
    assert!(b2 <= Duration::from_secs(5));
}

#[test]
fn test_redact_trace_url() {
    let url = "https://api.openalex.org/works?api_key=secret-12345&foo=bar&token=secret-token";
    let redacted = redact_trace_url(url);
    assert!(!redacted.contains("secret-12345"));
    assert!(!redacted.contains("secret-token"));
    assert!(redacted.contains("api_key=REDACTED"));
    assert!(redacted.contains("token=REDACTED"));
    assert!(redacted.contains("foo=bar"));
}

#[test]
fn test_engine_supported_providers_and_matching() {
    let providers = supported_providers();
    assert_eq!(providers.len(), 7);
    assert!(providers.contains(&"openalex"));
    assert!(providers.contains(&"crossref"));
    assert!(providers.contains(&"pubmed"));
    assert!(providers.contains(&"semantic_scholar"));
    assert!(providers.contains(&"dblp"));
    assert!(providers.contains(&"google_books"));
    assert!(providers.contains(&"open_library"));

    let mut seed = nib_codec::empty_canonical_metadata();
    seed.title = "Attention Is All You Need".to_string();
    seed.year = Some(2017);

    let mut cand = nib_codec::empty_canonical_metadata();
    cand.title = "Attention Is All You Need".to_string();
    cand.year = Some(2017);

    assert!(plausible_title_match(&seed, &cand));

    let mut bad_cand = nib_codec::empty_canonical_metadata();
    bad_cand.title = "Completely Unrelated Paper About Deep Learning".to_string();
    bad_cand.year = Some(2017);

    assert!(!plausible_title_match(&seed, &bad_cand));
}

#[test]
fn test_openalex_abstract_reconstruction() {
    let mut inv = BTreeMap::new();
    inv.insert("Quantum".to_string(), vec![0]);
    inv.insert("computing".to_string(), vec![1]);
    inv.insert("is".to_string(), vec![2]);
    inv.insert("fast".to_string(), vec![3]);

    let abs = reconstruct_openalex_abstract(&inv);
    assert_eq!(abs, "Quantum computing is fast");
}
