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
  { id: 'search', keys: 'Cmd/Ctrl + K', description: 'Focus global search' },
  { id: 'new', keys: 'Cmd/Ctrl + N', description: 'Open a new reference' },
  { id: 'save', keys: 'Cmd/Ctrl + S', description: 'Save the active metadata editor' },
  { id: 'sidebar', keys: 'Cmd/Ctrl + [', description: 'Toggle the library sidebar' },
  { id: 'inspector', keys: 'Cmd/Ctrl + ]', description: 'Toggle the inspector' },
  { id: 'delete', keys: 'Delete', description: 'Ask before deleting the selected reference' },
  { id: 'escape', keys: 'Escape', description: 'Close the active dialog or reader' },
  { id: 'help', keys: '?', description: 'Open shortcut help' },
  { id: 'console', keys: 'Cmd/Ctrl + Shift + P', description: 'Open the safe FTS command console' }
];

export function isShortcut(event: KeyboardEvent, id: ShortcutDefinition['id']): boolean {
  switch (id) {
    case 'search': return commandKey(event, 'k');
    case 'new': return commandKey(event, 'n');
    case 'save': return commandKey(event, 's');
    case 'sidebar': return commandKey(event, '[');
    case 'inspector': return commandKey(event, ']');
    case 'console': return (event.metaKey || event.ctrlKey) && event.shiftKey && event.key.toLowerCase() === 'p';
    case 'delete': return event.key === 'Delete';
    case 'escape': return event.key === 'Escape';
    case 'help': return event.key === '?';
  }
}
