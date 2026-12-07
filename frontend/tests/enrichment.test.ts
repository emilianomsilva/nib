import { describe, expect, it } from 'vitest';
import { isSelectableEnrichmentField, selectableEnrichmentFields } from '../src/features/enrichment/diff';

describe('enrichment field selection', () => {
  const fields = [
    { field: 'title', action: 'changed' as const, before: 'old', candidate: 'new', locked: false },
    { field: 'doi', action: 'unchanged' as const, before: '10/x', candidate: '10/x', locked: false },
    { field: 'authors', action: 'changed' as const, before: [], candidate: ['A'], locked: true },
    { field: 'journal', action: 'added' as const, candidate: 'Journal', locked: false }
  ];

  it('selects only candidate changes that are not locked', () => {
    expect(selectableEnrichmentFields(fields)).toEqual(['title', 'journal']);
    const titleField = fields[0];
    const doiField = fields[1];
    expect(titleField).toBeDefined();
    expect(doiField).toBeDefined();
    if (titleField && doiField) {
      expect(isSelectableEnrichmentField(titleField)).toBe(true);
      expect(isSelectableEnrichmentField(doiField)).toBe(false);
    }
  });
});
