//! Deterministic bibliographic reference codecs and citation formatters for Toth.
//!
//! Supports BibTeX, RIS, and CSL-JSON serialization and parsing, as well as APA,
//! MLA, and Chicago citation formatting.

pub mod bibtex;
pub mod cite;
pub mod csljson;
pub mod error;
pub mod parser;
pub mod ris;
pub mod types;

pub use bibtex::{
    auto_generate_cite_key, escape_bibtex, parse_bibtex, render_bibtex, unescape_bibtex,
};
pub use cite::{cite_abnt, cite_apa, cite_chicago, cite_mla};
pub use csljson::{parse_csl_json, render_csl_json, render_csl_json_collection};
pub use error::CodecError;
pub use parser::{detect_format, parse_document};
pub use ris::{parse_ris, render_ris};
pub use types::{classify_document_type, empty_canonical_metadata, parse_document_type};
