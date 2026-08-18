import { describe, expect, it } from 'vitest';
import { parseCommand, tokenizeCommand } from '../src/features/console/command';
import { COMMAND_NAMES, formatHelp, suggestCommands } from '../src/features/console/help';

describe('browser terminal command parser', () => {
  it('keeps quoted arguments together and accepts the toth prefix', () => {
    expect(tokenizeCommand('toth update 12 --title "A quoted title"')).toEqual(['toth', 'update', '12', '--title', 'A quoted title']);
    expect(parseCommand('toth update 12 --title "A quoted title"')).toEqual({
      name: 'update',
      args: ['12'],
      options: { title: 'A quoted title' }
    });
  });

  it('supports colon commands and boolean options', () => {
    expect(parseCommand(':delete 12 --yes')).toEqual({ name: 'delete', args: ['12'], options: { yes: true } });
  });

  it('rejects unterminated quotes', () => {
    expect(() => parseCommand('search "missing')).toThrow('unterminated quoted argument');
  });

  it('keeps the help catalog aligned with the supported command surface', () => {
    expect(COMMAND_NAMES.has('search')).toBe(true);
    expect(COMMAND_NAMES.has('query')).toBe(true);
    expect(COMMAND_NAMES.has('blob-gc')).toBe(true);
    expect(formatHelp('search')).toEqual(expect.arrayContaining([
      expect.stringContaining('Search references'),
      expect.stringContaining('Usage: search <text>')
    ]));
  });

  it('supports overview help, aliases, and typo suggestions', () => {
    expect(formatHelp()).toEqual(expect.arrayContaining([
      'Browser-safe Toth commands:',
      expect.stringContaining('search (query)')
    ]));
    expect(formatHelp('query')[0]).toContain('alias: query');
    expect(formatHelp('dedup')).toEqual(expect.arrayContaining([
      expect.stringContaining('Subcommands: review; show <review-id>; resolve')
    ]));
    expect(suggestCommands('serach')).toContain('search');
    expect(formatHelp('serach')).toEqual(expect.arrayContaining([
      'Unknown command: serach',
      expect.stringContaining('Did you mean: search?')
    ]));
  });
});
