use toth_etl::metadata::CanonicalMetadata;

use crate::bibtex::parse_bibtex;
use crate::csljson::parse_csl_json;
use crate::error::CodecError;
use crate::ris::parse_ris;

/// Detects the bibliographic interchange format from content.
pub fn detect_format(content: &str) -> Option<&'static str> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return None;
    }

    if trimmed.starts_with('@') {
        return Some("bibtex");
    }

    if trimmed.starts_with("TY  - ") || trimmed.starts_with("TY - ") {
        return Some("ris");
    }

    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return Some("csl-json");
    }

    // Secondary line scan
    for line in trimmed.lines().take(10) {
        let l = line.trim();
        if l.starts_with('@') {
            return Some("bibtex");
        }
        if l.starts_with("TY  - ") || l.starts_with("TY - ") {
            return Some("ris");
        }
    }

    None
}

/// Parse decodes a lightweight bibliographic interchange payload into canonical metadata records.
pub fn parse_document(format: &str, content: &str) -> Result<Vec<CanonicalMetadata>, CodecError> {
    let fmt_lower = format.trim().to_lowercase();
    let effective_format = if fmt_lower.is_empty() || fmt_lower == "auto" {
        detect_format(content)
            .ok_or_else(|| CodecError::UnsupportedFormat("unknown".to_string()))?
    } else {
        fmt_lower.as_str()
    };

    match effective_format {
        "bibtex" | "biblatex" | "bib" => parse_bibtex(content),
        "ris" => parse_ris(content),
        "csljson" | "csl-json" | "json" => parse_csl_json(content),
        other => Err(CodecError::UnsupportedFormat(other.to_string())),
    }
}
