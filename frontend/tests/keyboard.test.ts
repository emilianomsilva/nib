import { describe, expect, it } from 'vitest';
import { isShortcut, shortcutDefinitions } from '../src/lib/keyboard';

describe('keyboard shortcuts', () => {
  it('centralizes the existing and new global shortcuts', () => {
    expect(shortcutDefinitions.map((shortcut) => shortcut.id)).toEqual(['search', 'new', 'save', 'sidebar', 'inspector', 'delete', 'escape', 'help', 'console']);
    expect(isShortcut(new KeyboardEvent('keydown', { key: 'p', ctrlKey: true, shiftKey: true }), 'console')).toBe(true);
    expect(isShortcut(new KeyboardEvent('keydown', { key: '?' }), 'help')).toBe(true);
    expect(isShortcut(new KeyboardEvent('keydown', { key: 'k', metaKey: true }), 'search')).toBe(true);
  });
});
