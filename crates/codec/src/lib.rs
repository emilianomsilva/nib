//! Deterministic bibliographic reference codecs and citation formatters for Nib.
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
    auto_generate_cite_key, escape_bibtex, parse_bibtex, parse_bibtex_with_attachments,
    render_bibtex, render_bibtex_with_attachments, unescape_bibtex, BibtexAttachment, BibtexRecord,
};
pub use cite::{cite_abnt, cite_apa, cite_chicago, cite_mla};
pub use csljson::{parse_csl_json, render_csl_json, render_csl_json_collection};
pub use error::CodecError;
pub use parser::{detect_format, parse_document};
pub use ris::{parse_ris, render_ris};
pub use types::{classify_document_type, empty_canonical_metadata, parse_document_type};
