import type { ItemSummary } from '../src/api/types';

export function itemFixture(overrides: Partial<ItemSummary> = {}): ItemSummary {
  return {
    id: 7,
    sha256: null,
    document_type: 'journal-article',
    title: 'A study of bounded interfaces',
    authors: ['Ada Lovelace', 'Grace Hopper'],
    year: 2026,
    doi: '10.1234/example',
    isbn: null,
    arxiv_id: null,
    pmid: null,
    pmcid: null,
    abstract_text: 'An abstract.',
    journal: 'Journal of Toth',
    volume: '2',
    issue: '1',
    pages: '1–10',
    publisher: 'Toth Press',
    url: 'https://example.test/item',
    starred: false,
    tags: ['research'],
    version: 4,
    created_at: '2026-08-09T00:00:00Z',
    updated_at: '2026-08-09T00:00:00Z',
    ...overrides
  };
}
