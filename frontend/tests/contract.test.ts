import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

interface OpenApiDocument {
  paths?: Record<string, Record<string, unknown>>;
}

const frontendCalls: Array<readonly [string, string]> = [
  ['/health', 'get'], ['/schema', 'get'], ['/metrics', 'get'], ['/database/revision', 'get'], ['/maintenance/blob-gc', 'post'],
  ['/items/page', 'get'], ['/items/{id}', 'get'], ['/items/{id}', 'put'], ['/items/{id}', 'delete'], ['/items', 'post'],
  ['/items/{id}/metadata', 'get'], ['/items/{id}/metadata', 'put'], ['/items/{id}/collections', 'get'],
  ['/items/{id}/attachments', 'get'], ['/items/{id}/attachments', 'post'], ['/attachments/{id}', 'get'], ['/attachments/{id}', 'delete'], ['/attachments/{id}/file', 'get'],
  ['/items/{id}/chunks', 'get'], ['/chunks/{id}', 'get'],
  ['/search', 'post'], ['/search/rebuild', 'post'], ['/search/reindex', 'post'],
  ['/collections', 'get'], ['/collections', 'post'], ['/collections/{id}', 'get'], ['/collections/{id}', 'delete'], ['/collections/{id}/items/{item_id}', 'post'], ['/collections/{id}/items/{item_id}', 'delete'],
  ['/tags', 'get'], ['/tags', 'post'], ['/tags/{id}', 'delete'], ['/items/{id}/tags/{tag_id}', 'post'], ['/items/{id}/tags/{tag_id}', 'delete'],
  ['/saved-searches', 'get'], ['/saved-searches', 'post'], ['/saved-searches/{id}', 'delete'],
  ['/notes', 'get'], ['/notes', 'post'], ['/notes/{id}', 'get'], ['/notes/{id}', 'put'], ['/notes/{id}', 'delete'],
  ['/annotations', 'get'], ['/annotations', 'post'], ['/annotations/{id}', 'delete'],
  ['/citations', 'get'], ['/citations', 'post'], ['/citations/{id}', 'delete'],
  ['/enrichment/providers', 'get'], ['/items/{id}/enrichment/preview', 'post'], ['/items/{id}/enrichment/apply', 'post'], ['/items/{id}/enrichment/history', 'get'], ['/enrich', 'post'],
  ['/import', 'post'], ['/ingest', 'post'], ['/index-paths', 'post'], ['/export', 'post'], ['/backup/export', 'get'], ['/cite', 'post'],
  ['/jobs', 'get'], ['/jobs/{id}', 'get'], ['/jobs/{id}/retry', 'post'], ['/dedup/candidates', 'get'], ['/dedup/merge', 'post'], ['/dedup/auto', 'post'],
  ['/dedup/reviews/preview', 'post'], ['/dedup/reviews', 'get'], ['/dedup/reviews/{id}', 'get'], ['/dedup/reviews/{id}/resolve', 'post'],
  ['/maintenance/filename-proposals', 'post'], ['/maintenance/filename-proposals/apply', 'post'], ['/maintenance/file-operations/{operation_id}', 'get']
];

describe('backend contract snapshot', () => {
  it('documents every route and method used by the frontend resources', () => {
    const document = JSON.parse(readFileSync(resolve('../docs/contracts/backend-openapi.snapshot.json'), 'utf8')) as OpenApiDocument;
    const paths = document.paths ?? {};
    const missing = frontendCalls.filter(([path, method]) => !paths[path]?.[method]);
    expect(missing, `Undocumented frontend calls: ${JSON.stringify(missing)}`).toEqual([]);
  });
});
