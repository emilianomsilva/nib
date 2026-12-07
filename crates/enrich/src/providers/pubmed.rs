use std::sync::Arc;

use async_trait::async_trait;
use nib_etl::metadata::{CanonicalMetadata, Creator, CreatorRole, FieldProvenance};
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use reqwest::Client;
use serde::Deserialize;

use super::{AcademicProvider, LookupQuery};
use crate::error::EnrichError;
use crate::normalize::{
    normalize_arxiv_id, normalize_doi, normalize_issn, normalize_language, normalize_pmcid,
    normalize_pmid, page_count_from_range, sync_identifiers,
};
use crate::rate_limiter::{CircuitBreaker, TokenBucket};

pub struct PubMedProvider {
    rate_limiter: Arc<TokenBucket>,
    circuit_breaker: Arc<CircuitBreaker>,
    api_key: Option<String>,
    user_agent: String,
}

impl PubMedProvider {
    pub fn new(
        rate_limiter: Arc<TokenBucket>,
        circuit_breaker: Arc<CircuitBreaker>,
        api_key: Option<String>,
        mailto: Option<&str>,
    ) -> Self {
        let ua = if let Some(m) = mailto {
            format!("Nib/0.1 (https://github.com/nib-rs/nib; mailto:{})", m)
        } else {
            "Nib/0.1 (https://github.com/nib-rs/nib)".to_string()
        };
        Self {
            rate_limiter,
            circuit_breaker,
            api_key,
            user_agent: ua,
        }
    }
}

#[async_trait]
impl AcademicProvider for PubMedProvider {
    fn name(&self) -> &'static str {
        "pubmed"
    }

    fn rank(&self) -> i32 {
        3
    }

    async fn lookup(
        &self,
        client: &Client,
        query: &LookupQuery,
    ) -> Result<Option<CanonicalMetadata>, EnrichError> {
        if !self.circuit_breaker.allow() {
            return Ok(None);
        }

        self.rate_limiter.acquire().await;

        let pmid_to_fetch = if let Some(ref pmid) = query.pmid {
            Some(normalize_pmid(pmid))
        } else if let Some(ref doi) = query.doi {
            // ESearch by DOI
            let encoded: String = url::form_urlencoded::byte_serialize(doi.as_bytes()).collect();
            let mut search_url = format!(
                "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esearch.fcgi?db=pubmed&term={}&retmode=json&retmax=1",
                encoded
            );
            if let Some(ref k) = self.api_key {
                search_url.push_str("&api_key=");
                search_url.push_str(k);
            }
            let resp = client
                .get(&search_url)
                .header("User-Agent", &self.user_agent)
                .send()
                .await;
            if let Ok(r) = resp {
                if r.status().is_success() {
                    if let Ok(body) = r.text().await {
                        #[derive(Deserialize)]
                        struct ESearchResult {
                            esearchresult: Option<ESearchData>,
                        }
                        #[derive(Deserialize)]
                        struct ESearchData {
                            idlist: Option<Vec<String>>,
                        }
                        if let Ok(res) = serde_json::from_str::<ESearchResult>(&body) {
                            res.esearchresult
                                .and_then(|d| d.idlist)
                                .and_then(|ids| ids.into_iter().next())
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            }
        } else if let Some(ref title) = query.title {
            let encoded: String = url::form_urlencoded::byte_serialize(title.as_bytes()).collect();
            let mut search_url = format!(
                "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esearch.fcgi?db=pubmed&term={}&retmode=json&retmax=1",
                encoded
            );
            if let Some(ref k) = self.api_key {
                search_url.push_str("&api_key=");
                search_url.push_str(k);
            }
            let resp = client
                .get(&search_url)
                .header("User-Agent", &self.user_agent)
                .send()
                .await;
            if let Ok(r) = resp {
                if r.status().is_success() {
                    if let Ok(body) = r.text().await {
                        #[derive(Deserialize)]
                        struct ESearchResult {
                            esearchresult: Option<ESearchData>,
                        }
                        #[derive(Deserialize)]
                        struct ESearchData {
                            idlist: Option<Vec<String>>,
                        }
                        if let Ok(res) = serde_json::from_str::<ESearchResult>(&body) {
                            res.esearchresult
                                .and_then(|d| d.idlist)
                                .and_then(|ids| ids.into_iter().next())
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        let pmid = match pmid_to_fetch {
            Some(p) if !p.trim().is_empty() => p,
            _ => return Ok(None),
        };

        let mut fetch_url = format!(
            "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/efetch.fcgi?db=pubmed&id={}&retmode=xml",
            url::form_urlencoded::byte_serialize(pmid.as_bytes()).collect::<String>()
        );
        if let Some(ref k) = self.api_key {
            fetch_url.push_str("&api_key=");
            fetch_url.push_str(k);
        }

        let resp = client
            .get(&fetch_url)
            .header("User-Agent", &self.user_agent)
            .send()
            .await;

        match resp {
            Ok(r) => {
                if r.status() == 429 {
                    self.circuit_breaker.record_429();
                    return Err(EnrichError::RateLimited { provider: "pubmed" });
                }
                if !r.status().is_success() {
                    return Ok(None);
                }
                self.circuit_breaker.record_success();

                let body = r.text().await.map_err(EnrichError::Http)?;
                let items = parse_pubmed_xml(&body)?;
                Ok(items.into_iter().next())
            }
            Err(e) => Err(EnrichError::Http(e)),
        }
    }
}

fn parse_pubmed_month(m: &str) -> Option<u32> {
    let s = m.trim().to_lowercase();
    if let Ok(n) = s.parse::<u32>() {
        if (1..=12).contains(&n) {
            return Some(n);
        }
    }
    match s.as_str() {
        "jan" | "january" => Some(1),
        "feb" | "february" => Some(2),
        "mar" | "march" => Some(3),
        "apr" | "april" => Some(4),
        "may" => Some(5),
        "jun" | "june" => Some(6),
        "jul" | "july" => Some(7),
        "aug" | "august" => Some(8),
        "sep" | "september" => Some(9),
        "oct" | "october" => Some(10),
        "nov" | "november" => Some(11),
        "dec" | "december" => Some(12),
        _ => None,
    }
}

/// Parses PubMed XML payloads into a list of CanonicalMetadata records.
pub fn parse_pubmed_xml(xml: &str) -> Result<Vec<CanonicalMetadata>, EnrichError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut results = Vec::new();
    let mut tag_stack: Vec<String> = Vec::new();

    // Current article state
    let mut in_article = false;
    let mut title = String::new();
    let mut pmid: Option<String> = None;
    let mut pmcid: Option<String> = None;
    let mut doi: Option<String> = None;
    let mut arxiv_id: Option<String> = None;
    let mut journal: Option<String> = None;
    let mut journal_abbr: Option<String> = None;
    let mut volume: Option<String> = None;
    let mut issue: Option<String> = None;
    let mut pages: Option<String> = None;
    let mut issn: Option<String> = None;
    let mut language: Option<String> = None;
    let mut abstract_parts: Vec<String> = Vec::new();
    let mut topics: Vec<String> = Vec::new();
    let mut authors: Vec<String> = Vec::new();

    // Date state
    let mut year_str = String::new();
    let mut month_str = String::new();
    let mut day_str = String::new();
    let mut medline_date = String::new();

    // Current author state
    let mut current_fore = String::new();
    let mut current_last = String::new();
    let mut current_collab = String::new();

    // Current attribute state
    let mut current_article_id_type = String::new();

    let mut buf = Vec::new();
    let medline_year_re = regex::Regex::new(r"\b(\d{4})\b").unwrap();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name.eq_ignore_ascii_case("PubmedArticle") {
                    in_article = true;
                    title.clear();
                    pmid = None;
                    pmcid = None;
                    doi = None;
                    arxiv_id = None;
                    journal = None;
                    journal_abbr = None;
                    volume = None;
                    issue = None;
                    pages = None;
                    issn = None;
                    language = None;
                    abstract_parts.clear();
                    topics.clear();
                    authors.clear();
                    year_str.clear();
                    month_str.clear();
                    day_str.clear();
                    medline_date.clear();
                } else if name.eq_ignore_ascii_case("Author") {
                    current_fore.clear();
                    current_last.clear();
                    current_collab.clear();
                } else if name.eq_ignore_ascii_case("ArticleId") {
                    current_article_id_type.clear();
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref().eq_ignore_ascii_case(b"IdType") {
                            current_article_id_type =
                                String::from_utf8_lossy(attr.value.as_ref()).to_string();
                        }
                    }
                }
                tag_stack.push(name);
            }
            Ok(Event::End(ref e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name.eq_ignore_ascii_case("Author") {
                    let fore = current_fore.trim();
                    let last = current_last.trim();
                    let collab = current_collab.trim();
                    if !fore.is_empty() && !last.is_empty() {
                        authors.push(format!("{} {}", fore, last));
                    } else if !last.is_empty() {
                        authors.push(last.to_string());
                    } else if !collab.is_empty() {
                        authors.push(collab.to_string());
                    }
                    current_fore.clear();
                    current_last.clear();
                    current_collab.clear();
                } else if name.eq_ignore_ascii_case("PubmedArticle") && in_article {
                    if !title.trim().is_empty() {
                        let mut meta = nib_codec::empty_canonical_metadata();
                        meta.title = title.trim().to_string();
                        for a in &authors {
                            meta.authors.push(a.clone());
                            meta.creators.push(Creator {
                                name: a.clone(),
                                role: CreatorRole::Author,
                            });
                        }
                        meta.journal = journal.take();
                        meta.journal_abbreviation = journal_abbr.take();
                        meta.volume = volume.take();
                        meta.issue = issue.take();
                        if let Some(ref p) = pages {
                            meta.pages = Some(p.clone());
                            meta.number_of_pages = page_count_from_range(p);
                        }
                        meta.issn = issn.take().map(|s| normalize_issn(&s));
                        meta.doi = doi.take().map(|s| normalize_doi(&s));
                        meta.pmid = pmid.take().map(|s| normalize_pmid(&s));
                        meta.pmcid = pmcid.take().map(|s| normalize_pmcid(&s));
                        meta.arxiv_id = arxiv_id.take().map(|s| normalize_arxiv_id(&s));
                        meta.language = language.take().and_then(|s| normalize_language(&s));
                        if !abstract_parts.is_empty() {
                            meta.abstract_text = Some(abstract_parts.join(" "));
                        }
                        meta.topics = topics.clone();
                        meta.source_type = Some("article".to_string());
                        meta.source_type_raw = Some("Journal Article".to_string());

                        // Compute date and year
                        let mut year_num: Option<i32> = None;
                        if !year_str.is_empty() {
                            if let Ok(y) = year_str.parse::<i32>() {
                                year_num = Some(y);
                            }
                        } else if !medline_date.is_empty() {
                            if let Some(caps) = medline_year_re.captures(&medline_date) {
                                if let Ok(y) = caps[1].parse::<i32>() {
                                    year_num = Some(y);
                                }
                            }
                        }

                        if let Some(y) = year_num {
                            meta.year = Some(y);
                            let month_num = parse_pubmed_month(&month_str);
                            let day_num = day_str
                                .parse::<u32>()
                                .ok()
                                .filter(|&d| (1..=31).contains(&d));
                            match (month_num, day_num) {
                                (Some(m), Some(d)) => {
                                    meta.date = Some(format!("{:04}-{:02}-{:02}", y, m, d));
                                }
                                (Some(m), None) => {
                                    meta.date = Some(format!("{:04}-{:02}", y, m));
                                }
                                _ => {
                                    meta.date = Some(format!("{:04}", y));
                                }
                            }
                        }

                        sync_identifiers(&mut meta);

                        meta.provenance.insert(
                            "source_type".to_string(),
                            FieldProvenance {
                                source: "pubmed".to_string(),
                                field: "type".to_string(),
                            },
                        );
                        if meta.pmid.is_some() {
                            meta.provenance.insert(
                                "pmid".to_string(),
                                FieldProvenance {
                                    source: "pubmed".to_string(),
                                    field: "PMID".to_string(),
                                },
                            );
                        }

                        results.push(meta);
                    }
                    in_article = false;
                }
                tag_stack.pop();
            }
            Ok(Event::Text(ref e)) => {
                if !in_article {
                    continue;
                }
                let decoded = e.decode().unwrap_or_default();
                let text = quick_xml::escape::unescape(&decoded)
                    .map(|value| value.into_owned())
                    .unwrap_or_default();
                let text = text.trim();
                if text.is_empty() {
                    continue;
                }

                if let Some(current_tag) = tag_stack.last() {
                    let parent_tag = if tag_stack.len() >= 2 {
                        tag_stack[tag_stack.len() - 2].as_str()
                    } else {
                        ""
                    };

                    if current_tag.eq_ignore_ascii_case("ArticleTitle") {
                        title.push_str(text);
                    } else if current_tag.eq_ignore_ascii_case("PMID")
                        && parent_tag.eq_ignore_ascii_case("MedlineCitation")
                    {
                        pmid = Some(text.to_string());
                    } else if current_tag.eq_ignore_ascii_case("ForeName") {
                        current_fore.push_str(text);
                    } else if current_tag.eq_ignore_ascii_case("LastName") {
                        current_last.push_str(text);
                    } else if current_tag.eq_ignore_ascii_case("CollectiveName") {
                        current_collab.push_str(text);
                    } else if current_tag.eq_ignore_ascii_case("Title")
                        && parent_tag.eq_ignore_ascii_case("Journal")
                    {
                        journal = Some(text.to_string());
                    } else if current_tag.eq_ignore_ascii_case("ISOAbbreviation") {
                        journal_abbr = Some(text.to_string());
                        if journal.is_none() {
                            journal = Some(text.to_string());
                        }
                    } else if current_tag.eq_ignore_ascii_case("Volume") {
                        volume = Some(text.to_string());
                    } else if current_tag.eq_ignore_ascii_case("Issue") {
                        issue = Some(text.to_string());
                    } else if current_tag.eq_ignore_ascii_case("Year")
                        && parent_tag.eq_ignore_ascii_case("PubDate")
                    {
                        year_str = text.to_string();
                    } else if current_tag.eq_ignore_ascii_case("Month")
                        && parent_tag.eq_ignore_ascii_case("PubDate")
                    {
                        month_str = text.to_string();
                    } else if current_tag.eq_ignore_ascii_case("Day")
                        && parent_tag.eq_ignore_ascii_case("PubDate")
                    {
                        day_str = text.to_string();
                    } else if current_tag.eq_ignore_ascii_case("MedlineDate")
                        && parent_tag.eq_ignore_ascii_case("PubDate")
                    {
                        medline_date = text.to_string();
                    } else if current_tag.eq_ignore_ascii_case("MedlinePgn") {
                        pages = Some(text.to_string());
                    } else if current_tag.eq_ignore_ascii_case("ISSN") {
                        issn = Some(text.to_string());
                    } else if current_tag.eq_ignore_ascii_case("Language") {
                        language = Some(text.to_string());
                    } else if current_tag.eq_ignore_ascii_case("AbstractText") {
                        abstract_parts.push(text.to_string());
                    } else if current_tag.eq_ignore_ascii_case("DescriptorName")
                        || current_tag.eq_ignore_ascii_case("Keyword")
                    {
                        topics.push(text.to_string());
                    } else if current_tag.eq_ignore_ascii_case("ArticleId") {
                        match current_article_id_type.to_lowercase().as_str() {
                            "pubmed" => pmid = Some(text.to_string()),
                            "doi" => doi = Some(text.to_string()),
                            "pmc" => pmcid = Some(text.to_string()),
                            "arxiv" => arxiv_id = Some(text.to_string()),
                            _ => {}
                        }
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(EnrichError::Xml(e.to_string())),
            _ => {}
        }
        buf.clear();
    }

    Ok(results)
}
