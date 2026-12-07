export type Nullable<T> = T | null;
export type JsonPrimitive = string | number | boolean | null;
export type JsonValue = JsonPrimitive | JsonValue[] | { [key: string]: JsonValue };
export type JsonObject = { [key: string]: JsonValue };

export interface ErrorResponse {
  code: string;
  message: string;
  errors?: FieldError[];
  details?: JsonValue;
}

export interface FieldError {
  field: string;
  message: string;
}

export interface HealthResponse {
  status: 'ready' | 'degraded' | 'not_ready' | string;
  version: string;
  etl_reachable: boolean;
  enrichment_available: boolean;
  max_upload_bytes?: number;
  search_index_status?: 'ready' | 'rebuilding' | string;
  database_info: {
    path: string;
    status: string;
  };
}

export interface DatabaseRevisionResponse {
  revision: number;
}

export interface ItemSummary {
  id: number;
  sha256: Nullable<string>;
  document_type: string;
  title: string;
  authors: string[];
  year: Nullable<number>;
  doi: Nullable<string>;
  isbn: Nullable<string>;
  arxiv_id: Nullable<string>;
  pmid: Nullable<string>;
  pmcid: Nullable<string>;
  abstract_text: Nullable<string>;
  journal: Nullable<string>;
  volume: Nullable<string>;
  issue: Nullable<string>;
  pages: Nullable<string>;
  publisher: Nullable<string>;
  url: Nullable<string>;
  starred: boolean;
  tags: string[];
  version: number;
  created_at: string;
  updated_at: string;
}

export type ItemInput = Partial<Omit<ItemSummary, 'id' | 'version' | 'created_at' | 'updated_at'>> & {
  title: string;
  expected_version?: number;
};

export type LibrarySortField = 'title' | 'author' | 'year' | 'document_type' | 'journal' | 'publisher' | 'created_at' | 'updated_at' | 'id';

export interface LibraryQuery {
  limit?: number;
  cursor?: string;
  sort?: LibrarySortField;
  direction?: 'asc' | 'desc';
  type?: string;
  document_type?: string;
  author?: string;
  year_min?: number;
  year_max?: number;
  tag?: string;
  collection_id?: number;
  starred?: boolean;
}

export interface LibraryPage {
  items: ItemSummary[];
  next_cursor?: string;
  has_more: boolean;
  total_count?: number;
}

/** Legacy ID-cursor response retained for older API fixtures and adapters. */
export interface ItemPage {
  items: ItemSummary[];
  next_after: number;
  has_more: boolean;
}

export interface Creator {
  name: string;
  role: 'author' | 'editor' | 'translator' | 'compiler' | 'corporate' | string;
}

export interface Identifier {
  kind: 'doi' | 'isbn' | 'issn' | 'pmid' | 'pmcid' | 'arxiv' | string;
  value: string;
}

export interface FieldProvenance {
  source: string;
  field: string;
}

/** Canonical metadata v1 mirrors schemas/canonical-metadata-v1.schema.json. */
export interface CanonicalMetadata {
  schema_version: 1;
  title: string;
  authors: string[];
  journal: Nullable<string>;
  year: Nullable<number>;
  doi: Nullable<string>;
  abstract_text: Nullable<string>;
  topics: string[];
  oa_pdf_url: Nullable<string>;
  source_type: Nullable<string>;
  source_type_raw: Nullable<string>;
  is_retracted: Nullable<boolean>;
  volume: Nullable<string>;
  issue: Nullable<string>;
  pages: Nullable<string>;
  publisher: Nullable<string>;
  issn: Nullable<string>;
  isbn: Nullable<string>;
  url: Nullable<string>;
  editors: string[];
  cited_by_count: Nullable<number>;
  language: Nullable<string>;
  date: Nullable<string>;
  pmid: Nullable<string>;
  pmcid: Nullable<string>;
  arxiv_id: Nullable<string>;
  conference_name: Nullable<string>;
  series: Nullable<string>;
  place: Nullable<string>;
  journal_abbreviation: Nullable<string>;
  number_of_pages: Nullable<number>;
  short_title: Nullable<string>;
  rights: Nullable<string>;
  container_title: Nullable<string>;
  book_title: Nullable<string>;
  edition: Nullable<string>;
  chapter_number: Nullable<string>;
  institution: Nullable<string>;
  report_number: Nullable<string>;
  conference_date: Nullable<string>;
  site_title: Nullable<string>;
  access_date: Nullable<string>;
  creators: Creator[];
  identifiers: Identifier[];
  provenance: Record<string, FieldProvenance>;
  type_specific: Record<string, JsonValue>;
}

export interface MetadataUpdateResponse {
  item: ItemSummary;
  metadata: CanonicalMetadata;
}

export interface Collection {
  id: number;
  name: string;
  description: Nullable<string>;
  parent_id: Nullable<number>;
  created_at: string;
}

export interface CollectionInput {
  name: string;
  description?: Nullable<string>;
  parent_id?: Nullable<number>;
}

export interface Tag {
  id: number;
  name: string;
  created_at: string;
}

export interface SavedSearch {
  id: number;
  name: string;
  query: SearchQuery;
  created_at: string;
  updated_at: string;
}

export type SearchScope = 'items' | 'chunks' | 'both';

export interface SearchFilter {
  collection_id?: Nullable<number>;
  tag?: Nullable<string>;
  document_type?: Nullable<string>;
  starred?: Nullable<boolean>;
  author?: Nullable<string>;
  year_min?: Nullable<number>;
  year_max?: Nullable<number>;
}

export interface SearchPage {
  limit: number;
  offset: number;
}

export interface SearchQuery {
  query: string;
  scope: SearchScope;
  filter: SearchFilter;
  page: SearchPage;
}

export interface HighlightSpan {
  start: number;
  end: number;
}

export interface SnippetResult {
  text: string;
  spans: HighlightSpan[];
}

export interface SearchScoreComponents {
  bm25: number;
  identifier: number;
  title: number;
  authors: number;
  year: number;
  fulltext: number;
}

export interface SearchMatchResult {
  item_id: number;
  chunk_id?: Nullable<number>;
  entity_kind: string;
  title: string;
  section?: Nullable<string>;
  matched_field: string;
  snippet?: Nullable<SnippetResult>;
  score: number;
  score_components: SearchScoreComponents;
  page_start?: Nullable<number>;
  page_end?: Nullable<number>;
  source_locator: string;
}

export interface SearchResponse {
  matches: SearchMatchResult[];
  total: number;
  limit: number;
  offset: number;
  page: SearchPage;
  has_more: boolean;
  candidate_limited: boolean;
}

export interface Attachment {
  id: number;
  document_id: number;
  item_id: Nullable<number>;
  path: string;
  mime_type: Nullable<string>;
  size: number;
  sha256: string;
  blob_path: Nullable<string>;
}

export interface AttachmentUploadResult {
  attachment: Attachment;
  duplicate: boolean;
  chunk_count: number;
  warnings: string[];
}

export interface BlobRecoveryCandidate {
  blob_path: string;
  sha256: string;
  size: number;
}

export interface BlobRecoveryReport {
  applied: boolean;
  candidates: BlobRecoveryCandidate[];
  removed: string[];
}

export interface PurgeReport {
  documents: number;
  library_items: number;
  metadata: number;
  attachments: number;
  revisions: number;
  chunks: number;
  processing_states: number;
  jobs: number;
  collections: number;
  tags: number;
  notes: number;
  annotations: number;
  citations: number;
  enrichment_runs: number;
  saved_searches: number;
  external_files: number;
  filename_proposals: number;
  duplicate_reviews: number;
  file_operations: number;
  managed_blobs_removed: number;
  index_rebuilt: boolean;
  cleanup_errors: string[];
}

export interface FilenameProposal {
  id: number;
  external_file_id: number;
  item_id: number;
  role: string;
  current_name: string;
  current_path: string;
  proposed_name: string;
  proposed_path: string;
  metadata_source: string;
  metadata_fingerprint: string;
  expected_sha256: string;
  expected_size: number;
  expected_path_version: number;
  status: string;
  reason: string;
}

export interface FilenameProposalPreview {
  proposals: FilenameProposal[];
}

export interface FilenameProposalApplyResult {
  operation_id: string;
  applied: FilenameProposal[];
  conflicts: FilenameProposal[];
}

export interface DuplicateFile {
  external_file_id: number;
  role: string;
  name: string;
  path: string;
  storage_kind: string;
  state: string;
  sha256: string;
  size: number;
}

export interface DuplicateReview {
  id: number;
  left: ItemSummary;
  right: ItemSummary;
  match_reason: string;
  status: string;
  decision?: string;
  left_version: number;
  right_version: number;
  left_files: DuplicateFile[];
  right_files: DuplicateFile[];
}

export interface DuplicateReviewListResponse {
  reviews: DuplicateReview[];
}

export interface DuplicateResolutionResult {
  review?: DuplicateReview;
  operation_id?: string;
  trashed_paths: string[];
}

export interface FileOperation {
  id: number;
  operation_id: string;
  kind: string;
  external_file_id?: number;
  proposal_id?: number;
  review_id?: number;
  item_id?: number;
  source_path: string;
  target_path: string;
  expected_sha256: string;
  expected_size: number;
  expected_path_version: number;
  phase: string;
  error?: string;
  updated_at: string;
}

export interface FileOperationStatus {
  operation_id: string;
  operations: FileOperation[];
}

export interface Chunk {
  id: number;
  document_id: number;
  item_id: number;
  revision_id: number;
  ordinal: number;
  text: string;
  section: Nullable<string>;
  kind: string;
  page_start: Nullable<number>;
  page_end: Nullable<number>;
  char_start: number;
  char_end: number;
  source_locator: string;
}

export interface ChunkPage {
  chunks: Chunk[];
  has_more: boolean;
  next_after: number;
}

export interface Note {
  id: number;
  item_id: number;
  content: string;
  created_at: string;
  updated_at: string;
}

export interface Annotation {
  id: number;
  item_id: number;
  page: Nullable<number>;
  highlight: Nullable<string>;
  comment: Nullable<string>;
  bbox_json: Nullable<string>;
  created_at: string;
}

export interface CitationEdge {
  id: number;
  citing_item_id: number;
  cited_item_id: number;
  created_at: string;
}

export interface EnrichmentFieldChange {
  field: string;
  before?: JsonValue;
  candidate?: JsonValue;
  action: 'added' | 'changed' | 'unchanged' | 'locked' | string;
  source?: string;
  locked: boolean;
}

export interface EnrichmentReport {
  run_id: number;
  item_id: number;
  canonical_provider: string;
  requested_provider: string;
  providers_queried: string[];
  mode: string;
  fields: EnrichmentFieldChange[];
  warnings: string[];
  created_at?: string;
}

export interface EnrichmentPreviewResponse {
  item: ItemSummary;
  metadata: CanonicalMetadata;
  warnings: string[];
  report?: EnrichmentReport;
}

export interface EnrichmentApplyResponse {
  item: ItemSummary;
  report: EnrichmentReport;
  applied_fields: string[];
}

export interface EnrichmentProvidersResponse {
  canonical_provider: string;
  providers: string[];
}

export interface FieldDescriptor {
  name: string;
  label: string;
  kind: 'string' | 'number' | 'string_list' | 'creator_list' | 'boolean';
  target: 'canonical' | 'type_specific';
  required: boolean;
}

export interface ItemTypeDescriptor {
  name: string;
  label: string;
  fields: FieldDescriptor[];
}

export interface SchemaDescriptor {
  version: number;
  item_types: ItemTypeDescriptor[];
  creator_roles: string[];
  canonical_provider: string;
}

/** The 25 Nib document types, used as fallback when /schema is unavailable. */
export const NIB_DOCUMENT_TYPES: string[] = [
  'article',
  'book',
  'book-chapter',
  'book-review',
  'conference-abstract',
  'conference-paper',
  'data-paper',
  'dataset',
  'dissertation',
  'editorial',
  'erratum',
  'letter',
  'libguides',
  'other',
  'paratext',
  'peer-review',
  'preprint',
  'reference-entry',
  'report',
  'retraction',
  'review',
  'software',
  'software-paper',
  'standard',
  'supplementary-materials'
];

export interface IngestResponse {
  job_id: number;
  document_id: number;
  item_id: number;
  sha256: string;
  title: string;
  metadata: Nullable<CanonicalMetadata>;
  warnings: string[];
  duplicates: boolean;
  chunk_count: number;
  section_count: number;
  metadata_status?: string;
  chunk_status?: string;
}

export interface IndexStatsResponse {
  total_discovered: number;
  indexed_documents: number;
  skipped_documents: number;
  ignored_files: number;
  indexed_chunks: number;
  errors: string[];
}

export interface IndexRunResponse {
  id: number;
  status: 'queued' | 'running' | 'cancelling' | 'completed' | 'cancelled' | 'failed';
  phase: string;
  current_path?: string | null;
  total_discovered: number;
  processed_documents: number;
  indexed_documents: number;
  skipped_documents: number;
  ignored_files: number;
  indexed_chunks: number;
  errors: string[];
  events: string[];
}

export interface ProcessingState {
  document_id: number;
  item_id: number;
  metadata_status: string;
  chunk_status: string;
  chunk_error?: string;
  updated_at: string;
}

export type ChunkQueueResponse = Job | ProcessingState;

export interface ImportResponse {
  imported_count: number;
  errors: string[];
}

export interface ExportResponse {
  format: string;
  content: string;
  warnings: string[];
}

export interface CiteResponse {
  style: string;
  citation: string;
}

export interface Job {
  id: number;
  item_id: Nullable<number>;
  kind: string;
  status: string;
  payload_json: Nullable<string>;
  result_json: Nullable<string>;
  error: Nullable<string>;
  attempts: number;
  priority: number;
  not_before?: Nullable<string>;
  created_at: string;
  updated_at: string;
  lease_until?: Nullable<string>;
  heartbeat_at?: Nullable<string>;
}

export interface DedupCandidate {
  primary_item: ItemSummary;
  duplicate_item: ItemSummary;
  match_reason: string;
}

export interface DedupResult {
  merged_count: number;
  merged_ids: number[];
}

export interface EnrichLookupResponse {
  metadata: CanonicalMetadata;
  warnings: string[];
  providers_queried: string[];
}

export interface EnrichAllStats {
  total_items: number;
  enriched_items: number;
  unchanged_items: number;
  failed_items: number;
}
