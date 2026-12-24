import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    host: process.env.GRIDDO_DEV_HOST ?? '127.0.0.1',
    port: 5173,
    strictPort: true,
    // The window of the app talks to Rust directly. A browser goes through griddo-dev-server, which
    // only answers to who asked for this computer, so it has to see the name that the browser used.
    proxy: { '/api': { target: process.env.GRIDDO_DEV_SERVICE ?? 'http://127.0.0.1:4870', changeOrigin: false } },
  },
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.{ts,tsx}'],
    setupFiles: ['src/test/setup.ts'],
  },
});
