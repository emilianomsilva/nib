# Canonical Metadata Schema (v1)

This directory contains the language-neutral JSON Schema specification and test fixtures for `CanonicalMetadata` in the Nib workspace.

`schemas/canonical-metadata-v1.schema.json` is the sole authority for metadata representations in Nib.

---

## Schema Rules & Versioning Policy

### Versioning Rules
1. **Schema Versioning**: `schema_version` is fixed at `1` for the v1 schema specification.
2. **Additive Changes (Non-breaking)**:
   - Adding new optional scalar fields (must be nullable or optional with explicit null handling).
   - Adding new entries to `$defs` or expanding open dictionaries.
   - Non-breaking changes do NOT bump `schema_version`.
3. **Breaking Changes**:
   - Renaming or removing existing fields.
   - Changing field types or nullability contracts.
   - Modifying existing enum value constraints.
   - Breaking changes require creating a new schema file (`schemas/canonical-metadata-v2.schema.json`) with `schema_version` set to `2` and an explicit migration plan.

### Key Vocabulary Contracts
- **Document Types (`source_type`)**: Kebab-case string enum covering all 25 Nib work types: `article`, `book`, `book-chapter`, `book-review`, `conference-abstract`, `conference-paper`, `data-paper`, `dataset`, `dissertation`, `editorial`, `erratum`, `letter`, `libguides`, `other`, `paratext`, `peer-review`, `preprint`, `reference-entry`, `report`, `retraction`, `review`, `software`, `software-paper`, `standard`, `supplementary-materials`.
- **Raw Document Type (`source_type_raw`)**: Nullable string preserving original provider classification before normalization.
- **Creator Roles (`role`)**: Kebab-case string enum: `author`, `editor`, `translator`, `compiler`, `corporate`.
- **Identifier Kinds (`kind`)**: Kebab-case string enum: `doi`, `isbn`, `issn`, `pmid`, `pmcid`, `arxiv`.
- **Collections & Nullability**:
  - Every collection field (`authors`, `editors`, `topics`, `creators`, `identifiers`) MUST be an array (never `null`).
  - Every optional scalar field MUST be typed as `["type", "null"]` and explicitly serialized as value or `null`.
  - `additionalProperties` is set to `false` at top-level and in `$defs`, except inside `type_specific` which allows arbitrary key-value metadata stencils.

---

## Fixture Verification & Serialization Matrix

Fixtures in schemas/fixtures are the canonical schema corpus. They must be
validated across the Rust test paths when the schema changes. This document
describes the intended matrix; a release claim requires recorded command output
in docs/VALIDATION.md rather than this static table alone.

| Fixture File | Failure / Test Focus | Rust Serde Result | Schema Verdict | Status |
| :--- | :--- | :--- | :--- | :--- |
| `valid-v1.json` | Complete valid v1 record exercising all fields, collections, provenances, and type_specific | Valid `CanonicalMetadata` | VALID | PASS |
| `invalid-wrong-version.json` | `schema_version` is set to `2` (expected `1`) | Deserializes but violates version contract | INVALID | PASS |
| `invalid-missing-title.json` | `title` field omitted | Fails deserialization (`missing field title`) | INVALID | PASS |
| `invalid-null-title.json` | `title` is `null` (required non-null string) | Fails deserialization (`invalid type: null`) | INVALID | PASS |
| `invalid-array-as-scalar.json` | `authors` is a string instead of an array | Fails deserialization (`invalid type: string`) | INVALID | PASS |
| `invalid-bad-enum.json` | `source_type` has unknown string `magazine_article` | Valid string in Rust, fails schema enum constraint | INVALID | PASS |
| `invalid-legacy-source-type.json` | `source_type` has legacy string `journal-article` | Valid string in Rust, fails schema enum constraint | INVALID | PASS |
| `invalid-creator-role.json` | `creators[0].role` has unknown value `illustrator` | Fails deserialization (`unknown variant illustrator`) | INVALID | PASS |
| `invalid-identifier-kind.json` | `identifiers[0].kind` has unknown value `orcid` | Fails deserialization (`unknown variant orcid`) | INVALID | PASS |
| `invalid-additional-property.json` | Unexpected top-level field `unexpected_top_level_field` | Deserializes (Rust ignores extra fields), fails schema contract | INVALID | PASS |

---

## Automated Verification

To validate all fixtures against the JSON Schema using `jsonschema` (Draft 2020-12):

```bash
python3 -c "
import glob, json, jsonschema
schema = json.load(open('schemas/canonical-metadata-v1.schema.json'))
validator = jsonschema.Draft202012Validator(schema)
for path in sorted(glob.glob('schemas/fixtures/*.json')):
    data = json.load(open(path))
    valid = validator.is_valid(data)
    expected = 'valid-v1.json' in path
    assert valid == expected, f'Fixture {path} failed: valid={valid}, expected={expected}'
print('All fixtures verified successfully!')
"
```
