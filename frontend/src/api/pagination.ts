export interface CursorPage<T> {
  items: T[];
  nextAfter: number;
  hasMore: boolean;
}

export function appendCursorPage<T>(current: T[], page: CursorPage<T>): T[] {
  const ids = new Set(current.map((item) => stableKey(item)));
  return [...current, ...page.items.filter((item) => !ids.has(stableKey(item)))];
}

function stableKey(value: unknown): string {
  if (typeof value === 'object' && value !== null && 'id' in value) {
    const id = (value as { id?: unknown }).id;
    if (typeof id === 'number' || typeof id === 'string') return String(id);
  }
  return JSON.stringify(value);
}
