import { existsSync } from 'node:fs';
import { defineConfig } from '@playwright/test';

// Browser: der im System vorhandene Chrome (Downloads können gesperrt sein).
// Mit PW_CHROME lässt sich ein anderer Pfad angeben; fehlt die Datei, nimmt Playwright sein eigenes Chromium.
const chromePfad = process.env.PW_CHROME ?? '/usr/bin/google-chrome';
const eigenerChrome = existsSync(chromePfad) ? chromePfad : undefined;

export default defineConfig({
  testDir: 'tests/ui',
  fullyParallel: true,
  retries: 0,
  reporter: [['list']],
  snapshotPathTemplate: '{testDir}/bilder/{arg}{ext}',
  expect: {
    toHaveScreenshot: { animations: 'disabled', maxDiffPixels: 150 },
  },
  use: {
    baseURL: 'http://localhost:1420',
    browserName: 'chromium',
    viewport: { width: 1440, height: 900 },
    locale: 'de-DE',
    timezoneId: 'Europe/Berlin',
    launchOptions: eigenerChrome ? { executablePath: eigenerChrome } : {},
  },
  webServer: {
    command: 'npm run vorschau',
    url: 'http://localhost:1420',
    reuseExistingServer: true,
    timeout: 60_000,
  },
});
