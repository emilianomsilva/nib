use nib_etl::metadata::DocumentType;

use crate::health::{FieldDescriptor, ItemTypeDescriptor};

fn field(name: &str, label: &str, kind: &str, target: &str) -> FieldDescriptor {
    FieldDescriptor {
        name: name.to_string(),
        label: label.to_string(),
        kind: kind.to_string(),
        target: target.to_string(),
        required: false,
    }
}

fn canonical(name: &str, label: &str, kind: &str) -> FieldDescriptor {
    field(name, label, kind, "canonical")
}

fn core_fields() -> Vec<FieldDescriptor> {
    vec![
        canonical("title", "Title", "string"),
        canonical("authors", "Authors", "string_list"),
        canonical("year", "Year", "number"),
    ]
}

/// Registry of structured field recipes for all 25 Nib document types.
pub fn item_type_descriptors() -> Vec<ItemTypeDescriptor> {
    fn with_core(dt: DocumentType, extra: &[(&str, &str, &str)]) -> ItemTypeDescriptor {
        let mut fields = core_fields();
        for (name, label, kind) in extra {
            fields.push(canonical(name, label, kind));
        }
        ItemTypeDescriptor {
            name: dt.key().to_string(),
            label: title_case(dt.key()),
            fields,
        }
    }

    vec![
        with_core(
            DocumentType::Article,
            &[
                ("journal", "Journal", "string"),
                ("volume", "Volume", "string"),
                ("issue", "Issue", "string"),
                ("pages", "Pages", "string"),
                ("issn", "ISSN", "string"),
                ("doi", "DOI", "string"),
            ],
        ),
        with_core(
            DocumentType::Book,
            &[
                ("publisher", "Publisher", "string"),
                ("isbn", "ISBN", "string"),
                ("place", "Place", "string"),
                ("number_of_pages", "Number of pages", "number"),
                ("edition", "Edition", "string"),
                ("series", "Series", "string"),
            ],
        ),
        with_core(
            DocumentType::BookChapter,
            &[
                ("book_title", "Book title", "string"),
                ("chapter_number", "Chapter number", "string"),
                ("publisher", "Publisher", "string"),
                ("isbn", "ISBN", "string"),
                ("pages", "Pages", "string"),
                ("place", "Place", "string"),
                ("series", "Series", "string"),
                ("edition", "Edition", "string"),
                ("doi", "DOI", "string"),
            ],
        ),
        with_core(
            DocumentType::BookReview,
            &[
                ("journal", "Journal", "string"),
                ("volume", "Volume", "string"),
                ("issue", "Issue", "string"),
                ("pages", "Pages", "string"),
                ("issn", "ISSN", "string"),
                ("doi", "DOI", "string"),
            ],
        ),
        with_core(
            DocumentType::ConferenceAbstract,
            &[
                ("conference_name", "Conference", "string"),
                ("conference_date", "Conference date", "string"),
                ("place", "Place", "string"),
                ("doi", "DOI", "string"),
            ],
        ),
        with_core(
            DocumentType::ConferencePaper,
            &[
                ("conference_name", "Conference", "string"),
                ("conference_date", "Conference date", "string"),
                ("place", "Place", "string"),
                ("series", "Series", "string"),
                ("publisher", "Publisher", "string"),
                ("pages", "Pages", "string"),
                ("doi", "DOI", "string"),
            ],
        ),
        with_core(
            DocumentType::DataPaper,
            &[
                ("journal", "Journal", "string"),
                ("volume", "Volume", "string"),
                ("issue", "Issue", "string"),
                ("pages", "Pages", "string"),
                ("issn", "ISSN", "string"),
                ("doi", "DOI", "string"),
            ],
        ),
        with_core(
            DocumentType::Dataset,
            &[
                ("publisher", "Publisher", "string"),
                ("doi", "DOI", "string"),
                ("url", "URL", "string"),
                ("rights", "Rights", "string"),
                ("date", "Date", "string"),
            ],
        ),
        with_core(
            DocumentType::Dissertation,
            &[
                ("institution", "Institution", "string"),
                ("publisher", "Publisher", "string"),
                ("place", "Place", "string"),
                ("number_of_pages", "Number of pages", "number"),
                ("doi", "DOI", "string"),
                ("url", "URL", "string"),
            ],
        ),
        with_core(
            DocumentType::Editorial,
            &[
                ("journal", "Journal", "string"),
                ("volume", "Volume", "string"),
                ("issue", "Issue", "string"),
                ("pages", "Pages", "string"),
                ("issn", "ISSN", "string"),
                ("doi", "DOI", "string"),
            ],
        ),
        with_core(
            DocumentType::Erratum,
            &[
                ("journal", "Journal", "string"),
                ("volume", "Volume", "string"),
                ("issue", "Issue", "string"),
                ("pages", "Pages", "string"),
                ("issn", "ISSN", "string"),
                ("doi", "DOI", "string"),
            ],
        ),
        with_core(
            DocumentType::Letter,
            &[
                ("journal", "Journal", "string"),
                ("volume", "Volume", "string"),
                ("issue", "Issue", "string"),
                ("pages", "Pages", "string"),
                ("issn", "ISSN", "string"),
                ("doi", "DOI", "string"),
                ("date", "Date", "string"),
            ],
        ),
        with_core(
            DocumentType::Libguides,
            &[
                ("site_title", "Site title", "string"),
                ("institution", "Institution", "string"),
                ("publisher", "Publisher", "string"),
                ("url", "URL", "string"),
                ("access_date", "Access date", "string"),
                ("date", "Date", "string"),
            ],
        ),
        with_core(
            DocumentType::Other,
            &[
                ("publisher", "Publisher", "string"),
                ("url", "URL", "string"),
                ("doi", "DOI", "string"),
                ("date", "Date", "string"),
            ],
        ),
        with_core(
            DocumentType::Paratext,
            &[
                ("journal", "Journal", "string"),
                ("volume", "Volume", "string"),
                ("issue", "Issue", "string"),
                ("pages", "Pages", "string"),
                ("publisher", "Publisher", "string"),
                ("doi", "DOI", "string"),
            ],
        ),
        with_core(
            DocumentType::PeerReview,
            &[
                ("journal", "Journal", "string"),
                ("volume", "Volume", "string"),
                ("issue", "Issue", "string"),
                ("pages", "Pages", "string"),
                ("doi", "DOI", "string"),
                ("date", "Date", "string"),
            ],
        ),
        with_core(
            DocumentType::Preprint,
            &[
                ("doi", "DOI", "string"),
                ("arxiv_id", "arXiv ID", "string"),
                ("institution", "Institution", "string"),
                ("publisher", "Publisher", "string"),
                ("url", "URL", "string"),
            ],
        ),
        with_core(
            DocumentType::ReferenceEntry,
            &[
                ("book_title", "Book title", "string"),
                ("publisher", "Publisher", "string"),
                ("isbn", "ISBN", "string"),
                ("pages", "Pages", "string"),
                ("place", "Place", "string"),
                ("series", "Series", "string"),
                ("edition", "Edition", "string"),
                ("doi", "DOI", "string"),
                ("url", "URL", "string"),
            ],
        ),
        with_core(
            DocumentType::Report,
            &[
                ("report_number", "Report number", "string"),
                ("institution", "Institution", "string"),
                ("publisher", "Publisher", "string"),
                ("place", "Place", "string"),
                ("number_of_pages", "Number of pages", "number"),
                ("doi", "DOI", "string"),
                ("url", "URL", "string"),
            ],
        ),
        with_core(
            DocumentType::Retraction,
            &[
                ("journal", "Journal", "string"),
                ("volume", "Volume", "string"),
                ("issue", "Issue", "string"),
                ("pages", "Pages", "string"),
                ("doi", "DOI", "string"),
                ("issn", "ISSN", "string"),
            ],
        ),
        with_core(
            DocumentType::Review,
            &[
                ("journal", "Journal", "string"),
                ("volume", "Volume", "string"),
                ("issue", "Issue", "string"),
                ("pages", "Pages", "string"),
                ("issn", "ISSN", "string"),
                ("doi", "DOI", "string"),
            ],
        ),
        with_core(
            DocumentType::Software,
            &[
                ("publisher", "Publisher", "string"),
                ("url", "URL", "string"),
                ("doi", "DOI", "string"),
                ("rights", "Rights", "string"),
                ("institution", "Institution", "string"),
                ("edition", "Version", "string"),
            ],
        ),
        with_core(
            DocumentType::SoftwarePaper,
            &[
                ("journal", "Journal", "string"),
                ("volume", "Volume", "string"),
                ("issue", "Issue", "string"),
                ("pages", "Pages", "string"),
                ("issn", "ISSN", "string"),
                ("doi", "DOI", "string"),
                ("url", "URL", "string"),
            ],
        ),
        with_core(
            DocumentType::Standard,
            &[
                ("publisher", "Publisher", "string"),
                ("report_number", "Standard number", "string"),
                ("institution", "Institution", "string"),
                ("place", "Place", "string"),
                ("number_of_pages", "Number of pages", "number"),
                ("doi", "DOI", "string"),
                ("url", "URL", "string"),
            ],
        ),
        with_core(
            DocumentType::SupplementaryMaterials,
            &[
                ("container_title", "Container title", "string"),
                ("doi", "DOI", "string"),
                ("url", "URL", "string"),
                ("date", "Date", "string"),
            ],
        ),
    ]
}

fn title_case(kebab: &str) -> String {
    kebab
        .split('-')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_covers_all_25_document_types() {
        let descriptors = item_type_descriptors();
        let names: Vec<&str> = descriptors.iter().map(|d| d.name.as_str()).collect();
        let expected: Vec<&str> = DocumentType::ALL.iter().map(|dt| dt.key()).collect();
        assert_eq!(names, expected);
    }

    #[test]
    fn every_type_has_core_fields_and_label() {
        for descriptor in item_type_descriptors() {
            assert!(
                !descriptor.label.is_empty(),
                "{} has no label",
                descriptor.name
            );
            let core: Vec<&str> = descriptor.fields.iter().map(|f| f.name.as_str()).collect();
            for field in ["title", "authors", "year"] {
                assert!(
                    core.contains(&field),
                    "{} missing core field {field}",
                    descriptor.name
                );
            }
        }
    }

    #[test]
    fn article_recipe_has_journal_fields() {
        let article = item_type_descriptors()
            .into_iter()
            .find(|d| d.name == "article")
            .unwrap();
        let names: Vec<&str> = article.fields.iter().map(|f| f.name.as_str()).collect();
        assert!(names.contains(&"journal"));
        assert!(names.contains(&"doi"));
        assert!(names.contains(&"pages"));
    }

    #[test]
    fn title_case_converts_kebab() {
        assert_eq!(title_case("book-review"), "Book Review");
        assert_eq!(
            title_case("supplementary-materials"),
            "Supplementary Materials"
        );
        assert_eq!(title_case("article"), "Article");
    }
}
