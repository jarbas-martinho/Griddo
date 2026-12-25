import { join } from 'node:path';
import { defineConfig, devices } from '@playwright/test';

const ADDRESS = process.env.GRIDDO_DEV_ADDRESS ?? '127.0.0.1:4870';
/** A Chromium that is already on the computer, for where no browser can be downloaded. */
const CHROMIUM = process.env.GRIDDO_CHROMIUM;

const address = `http://${ADDRESS}`;
const env = (name: string, usual: string) => process.env[name] ?? usual;

const chromium = { name: 'chromium', use: { ...devices['Desktop Chrome'], launchOptions: CHROMIUM ? { executablePath: CHROMIUM } : {} } };
const webkit = { name: 'webkit', use: devices['Desktop Safari'] };

/** The whole app in a real browser, with a made-up iPhone. `npm run build` comes before. */
export default defineConfig({
  testDir: 'e2e',
  // These have a configuration of their own, playwright.installed.config.ts.
  testIgnore: 'installed/**',
  outputDir: 'test-results',
  fullyParallel: true,
  workers: 3,
  forbidOnly: Boolean(process.env.CI),
  retries: process.env.CI ? 1 : 0,
  timeout: 40_000,
  expect: { timeout: 8_000 },
  reporter: [['list'], ['html', { open: 'never' }]],
  use: { baseURL: address, locale: 'en-US', trace: 'on-first-retry' },
  // The window uses WebKit on Linux and on macOS, and Chromium on Windows. This is its usual size.
  projects: (CHROMIUM ? [chromium] : [chromium, webkit]).map(({ name, use }) => ({ name, use: { ...use, viewport: { width: 1280, height: 832 }, deviceScaleFactor: 1 } })),
  webServer: {
    command: 'cargo run --locked -q -p griddo-dev-server',
    cwd: join(import.meta.dirname, '../..'),
    url: address,
    // Docker and the CI start the server before, already built.
    reuseExistingServer: true,
    // The first time, it is also built.
    timeout: 600_000,
    env: {
      GRIDDO_DEV_ADDRESS: ADDRESS,
      GRIDDO_DEV_DELAY_MS: env('GRIDDO_DEV_DELAY_MS', '20'),
      GRIDDO_DEV_SITE: env('GRIDDO_DEV_SITE', join(import.meta.dirname, 'dist')),
    },
  },
});
