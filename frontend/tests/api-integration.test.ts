import { describe, expect, it, vi } from 'vitest';
import { createNibApi } from '../src/api';
import { itemFixture } from './fixtures';

describe('HTTP-level Nib workflow integration', () => {
  it('uses bounded backend commands for library, search, files, notes, ingest, and enrichment', async () => {
    const item = itemFixture();
    const calls: Array<{ method: string; path: string; body: unknown }> = [];
    const metadata = {
      schema_version: 1 as const,
      title: item.title,
      authors: item.authors,
      journal: item.journal,
      year: item.year,
      doi: item.doi,
      abstract_text: item.abstract_text,
      topics: item.tags,
      oa_pdf_url: null,
      source_type: item.document_type,
      source_type_raw: null,
      is_retracted: false,
      volume: item.volume,
      issue: item.issue,
      pages: item.pages,
      publisher: item.publisher,
      issn: null,
      isbn: item.isbn,
      url: item.url,
      editors: [],
      cited_by_count: null,
      language: null,
      date: null,
      pmid: null,
      pmcid: null,
      arxiv_id: null,
      conference_name: null,
      series: null,
      place: null,
      journal_abbreviation: null,
      number_of_pages: null,
      short_title: null,
      rights: null,
      container_title: null,
      book_title: null,
      edition: null,
      chapter_number: null,
      institution: null,
      report_number: null,
      conference_date: null,
      site_title: null,
      access_date: null,
      creators: item.authors.map((name) => ({ name, role: 'author' })),
      identifiers: [],
      provenance: {},
      type_specific: {}
    };
    const responseFor = (value: unknown, status = 200): Response => new Response(JSON.stringify(value), { status, headers: { 'content-type': 'application/json' } });

    vi.stubGlobal('fetch', vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const url = new URL(String(input), 'http://test.local');
      const body = init?.body instanceof FormData ? init.body : init?.body ? JSON.parse(String(init.body)) as unknown : null;
      calls.push({ method: init?.method ?? 'GET', path: `${url.pathname}${url.search}`, body });

      if (url.pathname === '/api/items/page') return responseFor({ items: [item], next_cursor: 'next-cursor', has_more: true });
      if (url.pathname === '/api/items/7' && init?.method === 'PUT') return responseFor(itemFixture({ title: 'Updated title', version: 5 }));
      if (url.pathname === '/api/items/7') return responseFor(item);
      if (url.pathname === '/api/items/7/metadata' && init?.method === 'PUT') return responseFor({ item: itemFixture({ version: 5 }), metadata });
      if (url.pathname === '/api/items/7/metadata') return responseFor(metadata);
      if (url.pathname === '/api/search') return responseFor({ matches: [], total: 0, limit: 80, offset: 0, page: { limit: 80, offset: 0 }, has_more: false, candidate_limited: false });
      if (url.pathname === '/api/ingest') return responseFor({ job_id: 10, document_id: 11, item_id: 7, sha256: 'abc', title: item.title, metadata, warnings: [], duplicates: false, chunk_count: 2, section_count: 1 }, 201);
      if (url.pathname === '/api/index-paths') return responseFor({ total_discovered: 2, indexed_documents: 2, skipped_documents: 0, ignored_files: 0, indexed_chunks: 4, errors: [] });
      if (url.pathname === '/api/import') return responseFor({ imported_count: 1, errors: [] });
      if (url.pathname === '/api/export') return responseFor({ format: 'zotero-bibtex', content: '@article{a}', warnings: [] });
      if (url.pathname === '/api/items/7/enrichment/preview') return responseFor({ item, metadata, warnings: [], report: { run_id: 12, item_id: 7, canonical_provider: 'openalex', requested_provider: 'auto', providers_queried: ['openalex'], mode: 'automatic', fields: [], warnings: [] } });
      if (url.pathname === '/api/items/7/enrichment/apply') return responseFor({ item: itemFixture({ version: 5 }), report: { run_id: 12, item_id: 7, canonical_provider: 'openalex', requested_provider: 'auto', providers_queried: ['openalex'], mode: 'apply', fields: [], warnings: [] }, applied_fields: ['title'] });
      if (url.pathname === '/api/items/7/attachments') return responseFor([]);
      if (url.pathname === '/api/notes' && init?.method === 'POST') return responseFor({ id: 20, item_id: 7, content: 'Note', created_at: '', updated_at: '' }, 201);
      if (url.pathname === '/api/notes' && url.search === '?item_id=7') return responseFor([]);
      return responseFor({ code: 'NOT_FOUND', message: `Unhandled test route ${url.pathname}${url.search}` }, 404);
    }));

    const api = createNibApi('/api');
    await expect(api.items.listPage({ sort: 'title', direction: 'desc', document_type: 'journal-article' })).resolves.toMatchObject({ items: [item], next_cursor: 'next-cursor', has_more: true });
    await expect(api.items.get(7)).resolves.toMatchObject({ id: 7 });
    await expect(api.items.update(7, { title: 'Updated title' }, 4)).resolves.toMatchObject({ version: 5 });
    await expect(api.items.metadata(7)).resolves.toMatchObject({ schema_version: 1 });
    await expect(api.items.updateMetadata(7, metadata, 4)).resolves.toMatchObject({ item: { version: 5 } });
    await expect(api.search.query({ query: 'bounded', scope: 'both', filter: {}, page: { limit: 80, offset: 0 } })).resolves.toMatchObject({ has_more: false });
    await expect(api.importExport.ingest(new File(['document'], 'paper.pdf', { type: 'application/pdf' }))).resolves.toMatchObject({ job_id: 10 });
    await expect(api.importExport.indexPaths(['/papers'], { copy: false })).resolves.toMatchObject({ indexed_documents: 2 });
    await expect(api.importExport.importText('bibtex', '@article{a,title={A}}')).resolves.toMatchObject({ imported_count: 1 });
    await expect(api.importExport.export('zotero-bibtex', [7])).resolves.toMatchObject({ format: 'zotero-bibtex', warnings: [] });
    await expect(api.enrichment.preview(7)).resolves.toMatchObject({ report: { run_id: 12 } });
    await expect(api.enrichment.apply(7, 12, ['title'], 4)).resolves.toMatchObject({ applied_fields: ['title'] });
    await expect(api.attachments.list(7)).resolves.toEqual([]);
    await expect(api.notes.list(7)).resolves.toEqual([]);
    await expect(api.notes.create(7, 'Note')).resolves.toMatchObject({ id: 20 });

    expect(calls.find((call) => call.path === '/api/items/page?sort=title&direction=desc&document_type=journal-article')?.method).toBe('GET');
    expect(calls.find((call) => call.path === '/api/search')?.body).toMatchObject({ page: { limit: 80, offset: 0 } });
    const ingestCall = calls.find((call) => call.path === '/api/ingest');
    expect(ingestCall?.body).toBeInstanceOf(FormData);
    expect((ingestCall?.body as FormData | undefined)?.get('file')).toBeInstanceOf(File);
    expect(calls.find((call) => call.path === '/api/index-paths')?.body).toMatchObject({ paths: ['/papers'], copy: false, no_enrich: false, force: false });
    expect(calls.find((call) => call.path === '/api/export')?.body).toMatchObject({ format: 'zotero-bibtex', item_ids: [7] });
    expect(calls.find((call) => call.path === '/api/items/7/enrichment/apply')?.body).toMatchObject({ run_id: 12, fields: ['title'], expected_version: 4 });
  });
});
