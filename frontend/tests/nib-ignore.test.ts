import { describe, expect, it } from 'vitest';
import { filterFolderUpload, isIgnored, parseNibIgnore } from '../src/lib/nibIgnore';

function folderFile(relPath: string, content = ''): File & { webkitRelativePath: string } {
  const file = new File([content], relPath.split('/').pop() ?? 'file');
  Object.defineProperty(file, 'webkitRelativePath', { value: relPath });
  Object.defineProperty(file, 'text', { value: async () => content });
  return file as File & { webkitRelativePath: string };
}

describe('nibIgnore', () => {
  it('parses comments, blank lines and negations', () => {
    const patterns = parseNibIgnore('# drafts\n\n*.tmp\n!keep.tmp\n/notes/private/\n');
    expect(patterns).toEqual(['*.tmp', '!keep.tmp', '/notes/private/']);
  });

  it('matches basename patterns at any depth', () => {
    expect(isIgnored('draft.tmp', ['*.tmp'])).toBe(true);
    expect(isIgnored('sub/draft.tmp', ['*.tmp'])).toBe(true);
    expect(isIgnored('sub/draft.txt', ['*.tmp'])).toBe(false);
  });

  it('matches anchored directory patterns', () => {
    expect(isIgnored('notes/private/paper.pdf', ['/notes/private/'])).toBe(true);
    expect(isIgnored('other/notes/private/paper.pdf', ['/notes/private/'])).toBe(false);
  });

  it('applies negation when it wins ordering', () => {
    expect(isIgnored('a.pdf', ['*.pdf', '!final.pdf'])).toBe(true);
    expect(isIgnored('final.pdf', ['*.pdf', '!final.pdf'])).toBe(false);
  });

  it('filters folder uploads and reports ignored counts', async () => {
    const files = [
      folderFile('papers/.nib_ignore', '*.tmp\n!keep.tmp\n'),
      folderFile('papers/a.pdf'),
      folderFile('papers/b.tmp'),
      folderFile('papers/sub/c.tmp'),
      folderFile('papers/sub/keep.tmp')
    ];
    const result = await filterFolderUpload(files);
    expect(result.ignored).toBe(2);
    const names = result.files.map((file) => file.name);
    expect(names).toContain('a.pdf');
    expect(names).toContain('keep.tmp');
    expect(names).not.toContain('b.tmp');
    expect(names).not.toContain('c.tmp');
    expect(names).not.toContain('.nib_ignore');
    expect(result.manifestError).toBe('');
  });

  it('passes through non-folder uploads untouched', async () => {
    const plain = [new File(['x'], 'a.pdf')];
    const result = await filterFolderUpload(plain);
    expect(result.files).toHaveLength(1);
    expect(result.ignored).toBe(0);
  });
});
