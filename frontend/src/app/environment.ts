declare global {
  interface Window {
    __TOTH_CONFIG__?: {
      apiBase?: string;
    };
  }
}

/// <reference types="vite/client" />

export interface FrontendEnvironment {
  apiBase: string;
}

export function loadEnvironment(): FrontendEnvironment {
  const configured = typeof window !== 'undefined' ? window.__TOTH_CONFIG__?.apiBase : undefined;
  const stored = typeof localStorage !== 'undefined' ? localStorage.getItem('toth.apiBase') : null;
  const direct = import.meta.env['VITE_TOTH_API_BASE'] as string | undefined;
  const desktop = typeof window !== 'undefined' &&
    (window.location.protocol === 'tauri:' ||
      window.location.hostname === 'tauri.localhost' ||
      window.location.hostname === 'asset.localhost');
  return { apiBase: configured || stored || direct || (desktop ? 'http://127.0.0.1:8095' : '/api') };
}
