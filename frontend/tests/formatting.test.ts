import { describe, expect, it } from 'vitest';
import { authorsLabel, asJsonValue, formatBytes, titleCase } from '../src/lib/formatting';

describe('formatting helpers', () => {
  it('keeps author labels bounded', () => {
    expect(authorsLabel(['One', 'Two', 'Three', 'Four'], 2)).toBe('One, Two et al.');
    expect(authorsLabel([])).toBe('Unknown author');
  });

  it('formats research-oriented labels and sizes', () => {
    expect(titleCase('journal-article')).toBe('Journal Article');
    expect(formatBytes(1024 * 1024)).toBe('1.0 MB');
  });

  it('narrows JSON-compatible values without accepting functions', () => {
    expect(asJsonValue({ nested: [true, 'value'] })).toEqual({ nested: [true, 'value'] });
    expect(asJsonValue(() => 'not json')).toBeUndefined();
  });
});
