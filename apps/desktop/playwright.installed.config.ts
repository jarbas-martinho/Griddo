import { defineConfig } from '@playwright/test';

/** The program that the installer left on this Windows or on this Mac, in its own window. Nothing has to be started before. */
export default defineConfig({
  testDir: 'e2e/installed',
  // Each system lets a test into the window in its own way.
  testMatch: process.platform === 'darwin' ? 'mac.spec.ts' : 'path.spec.ts',
  outputDir: 'test-results/installed',
  // There is only one window at a time: a second copy of the program brings the first one to the front.
  workers: 1,
  forbidOnly: Boolean(process.env.CI),
  // The demonstration takes as long as a real iPhone.
  timeout: 180_000,
  expect: { timeout: 30_000 },
  reporter: 'list',
});
