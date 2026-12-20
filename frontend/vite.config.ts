import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [svelte()],
  // Without it the tests get Svelte's server build, which shows nothing.
  resolve: process.env.VITEST ? { conditions: ['browser'] } : undefined,
  // The server's content policy refuses pictures written inside the styles.
  build: { assetsInlineLimit: 0 },
  server: {
    // In development the API runs on its own port (cargo run).
    proxy: { '/api': process.env.LUS_DESK_API ?? 'http://127.0.0.1:8080' }
  },
  test: {
    environment: 'happy-dom',
    include: ['src/**/*.test.ts']
  }
});
