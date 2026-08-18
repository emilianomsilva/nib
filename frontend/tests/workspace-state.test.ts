import { describe, expect, it } from 'vitest';
import { createWorkspaceState } from '../src/state/workspace.svelte';

describe('workspace display state', () => {
  it('persists independent light and dark palettes and typography', () => {
    localStorage.removeItem('toth.workspace');
    const workspace = createWorkspaceState();
    workspace.setTheme('light');
    workspace.setPalette('nordic-ice');

    expect(workspace.palette).toBe('nordic-ice');
    expect(document.documentElement.dataset['theme']).toBe('light');
    expect(document.documentElement.dataset['palette']).toBe('nordic-ice');

    workspace.setTheme('dark');
    workspace.setPalette('tokyo-midnight');

    expect(workspace.palette).toBe('tokyo-midnight');
    expect(document.documentElement.dataset['theme']).toBe('dark');
    expect(document.documentElement.dataset['palette']).toBe('tokyo-midnight');

    workspace.setFontFamily('humanist');
    workspace.setFontSize(16);

    expect(document.documentElement.dataset['font']).toBe('humanist');
    expect(document.documentElement.style.getPropertyValue('--fs-base')).toBe('16px');
  });
});
