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
    // Kleine Abweichungen der Kantenglättung zwischen Chrome-Versionen (gemessen: bis 0,13 % der Pixel)
    // sind erlaubt. Verrutschte Karten, fehlende Blöcke oder falsche Farben liegen weit darüber.
    toHaveScreenshot: { animations: 'disabled', maxDiffPixelRatio: 0.004, threshold: 0.25 },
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
