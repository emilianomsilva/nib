export function isTextInput(target: EventTarget | null): boolean {
  const element = target instanceof HTMLElement ? target : null;
  return element?.matches('input, textarea, select, [contenteditable="true"]') ?? false;
}

export function commandKey(event: KeyboardEvent, key: string): boolean {
  return (event.metaKey || event.ctrlKey) && event.key.toLowerCase() === key.toLowerCase();
}

export interface ShortcutDefinition {
  id: 'search' | 'new' | 'save' | 'sidebar' | 'inspector' | 'delete' | 'escape' | 'help' | 'console';
  keys: string;
  description: string;
}

export const shortcutDefinitions: ShortcutDefinition[] = [
  { id: 'search', keys: 'F1', description: 'Focus global search' },
  { id: 'new', keys: 'F2', description: 'Open a new reference' },
  { id: 'save', keys: 'F3', description: 'Save the active metadata editor' },
  { id: 'sidebar', keys: 'F4', description: 'Toggle the library sidebar' },
  { id: 'inspector', keys: 'F5', description: 'Toggle the inspector' },
  { id: 'console', keys: 'F6', description: 'Open the safe FTS command console' },
  { id: 'help', keys: 'F7', description: 'Open shortcut help' },
  { id: 'delete', keys: 'Delete', description: 'Ask before deleting the selected reference' },
  { id: 'escape', keys: 'Escape', description: 'Close the active dialog or reader' }
];

export function isShortcut(event: KeyboardEvent, id: ShortcutDefinition['id']): boolean {
  switch (id) {
    case 'search': return event.key === 'F1';
    case 'new': return event.key === 'F2';
    case 'save': return event.key === 'F3';
    case 'sidebar': return event.key === 'F4';
    case 'inspector': return event.key === 'F5';
    case 'console': return event.key === 'F6';
    case 'help': return event.key === 'F7';
    case 'delete': return event.key === 'Delete';
    case 'escape': return event.key === 'Escape';
  }
}
