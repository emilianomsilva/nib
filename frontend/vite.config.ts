import { defineConfig, loadEnv } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { fileURLToPath } from 'node:url';

export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, process.cwd(), '');
  const apiTarget = process.env['TOTH_API_URL'] || env['TOTH_API_URL'] || 'http://127.0.0.1:8095';
  const uiHost = process.env['TOTH_UI_HOST'] || env['TOTH_UI_HOST'] || '127.0.0.1';
  const uiPort = parsePort(process.env['TOTH_UI_PORT'] || env['TOTH_UI_PORT'], 4173);

  return {
    plugins: [svelte()],
    resolve: {
      alias: {
        $src: fileURLToPath(new URL('./src', import.meta.url))
      }
    },
    server: {
      host: uiHost,
      port: uiPort,
      proxy: {
        '/api': {
          target: apiTarget,
          changeOrigin: true,
          rewrite: (path) => path.replace(/^\/api/, '')
        }
      }
    },
    preview: {
      host: uiHost,
      port: uiPort
    },
    build: {
      target: 'es2022',
      sourcemap: true,
      emptyOutDir: true
    }
  };
});

function parsePort(value: string | undefined, fallback: number): number {
  const port = Number.parseInt(value ?? '', 10);
  return Number.isInteger(port) && port > 0 && port <= 65535 ? port : fallback;
}
