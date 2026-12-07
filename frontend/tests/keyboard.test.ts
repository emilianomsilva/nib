import { describe, expect, it } from 'vitest';
import { isShortcut, shortcutDefinitions } from '../src/lib/keyboard';

describe('keyboard shortcuts', () => {
  it('centralizes the existing and new global shortcuts', () => {
    expect(shortcutDefinitions.map((shortcut) => shortcut.id)).toEqual(['search', 'new', 'save', 'sidebar', 'inspector', 'console', 'help', 'delete', 'escape']);
    expect(isShortcut(new KeyboardEvent('keydown', { key: 'F1' }), 'search')).toBe(true);
    expect(isShortcut(new KeyboardEvent('keydown', { key: 'F2' }), 'new')).toBe(true);
    expect(isShortcut(new KeyboardEvent('keydown', { key: 'F3' }), 'save')).toBe(true);
    expect(isShortcut(new KeyboardEvent('keydown', { key: 'F4' }), 'sidebar')).toBe(true);
    expect(isShortcut(new KeyboardEvent('keydown', { key: 'F5' }), 'inspector')).toBe(true);
    expect(isShortcut(new KeyboardEvent('keydown', { key: 'F6' }), 'console')).toBe(true);
    expect(isShortcut(new KeyboardEvent('keydown', { key: 'F7' }), 'help')).toBe(true);
    expect(isShortcut(new KeyboardEvent('keydown', { key: 'Delete' }), 'delete')).toBe(true);
    expect(isShortcut(new KeyboardEvent('keydown', { key: 'Escape' }), 'escape')).toBe(true);
  });
});
