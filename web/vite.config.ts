import { defineConfig } from 'vite';
// @ts-expect-error plain JavaScript, like all scripts
import { builtPage } from './scripts/built-page.mjs';

// SharedArrayBuffer needs cross-origin isolation in dev, preview and production alike.
const headers = {
  'Cross-Origin-Opener-Policy': 'same-origin',
  'Cross-Origin-Embedder-Policy': 'require-corp',
};

export default defineConfig({
  plugins: [builtPage()],
  server: { host: '127.0.0.1', port: 5173, headers },
  preview: { host: '127.0.0.1', port: 5173, headers },
  build: { target: 'esnext', assetsInlineLimit: 0 },
  worker: { format: 'es' },
});
