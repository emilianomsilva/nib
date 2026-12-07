declare global {
  interface Window {
    __NIB_CONFIG__?: {
      apiBase?: string;
    };
  }
}

/// <reference types="vite/client" />

export interface FrontendEnvironment {
  apiBase: string;
}

export function isDesktopRuntime(): boolean {
  if (typeof window === 'undefined') return false;
  return (
    window.location.protocol === 'tauri:' ||
    window.location.hostname === 'tauri.localhost' ||
    window.location.hostname === 'asset.localhost' ||
    '__TAURI__' in window ||
    '__TAURI_INTERNALS__' in window
  );
}

export function loadEnvironment(): FrontendEnvironment {
  const configured = typeof window !== 'undefined' ? window.__NIB_CONFIG__?.apiBase : undefined;
  const stored = typeof localStorage !== 'undefined' ? localStorage.getItem('nib.apiBase') : null;
  const direct = import.meta.env['VITE_NIB_API_BASE'] as string | undefined;
  const desktop = isDesktopRuntime();
  return { apiBase: configured || stored || direct || (desktop ? '' : '/api') };
}
