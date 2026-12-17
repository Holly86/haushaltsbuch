import { existsSync } from 'node:fs';
import { defineConfig } from '@playwright/test';

// Browser: der im System vorhandene Chrome (Downloads können gesperrt sein).
// Mit PW_CHROME lässt sich ein anderer Pfad angeben; fehlt die Datei, nimmt Playwright sein eigenes Chromium.
const chromePfad = process.env.PW_CHROME ?? '/usr/bin/google-chrome';
const eigenerChrome = existsSync(chromePfad) ? chromePfad : undefined;

// Port der Vorschau. Arbeiten mehrere Kopien gleichzeitig, bekommt jede einen eigenen (VORSCHAU_PORT).
const port = Number(process.env.VORSCHAU_PORT ?? 1420);

export default defineConfig({
  testDir: 'tests/ui',
  fullyParallel: true,
  // PW_WORKERS=1 schont kleine Rechner, wenn mehrere Kopien gleichzeitig testen.
  workers: process.env.PW_WORKERS ? Number(process.env.PW_WORKERS) : undefined,
  retries: 0,
  reporter: [['list']],
  snapshotPathTemplate: '{testDir}/bilder/{arg}{ext}',
  expect: {
    // Kleine Abweichungen der Kantenglättung zwischen Chrome-Versionen (gemessen: bis 0,13 % der Pixel, erlaubt 0,2 %)
    // sind erlaubt. Verrutschte Karten, fehlende Blöcke oder falsche Farben liegen weit darüber.
    toHaveScreenshot: { animations: 'disabled', maxDiffPixelRatio: 0.002, threshold: 0.25 },
  },
  use: {
    baseURL: `http://localhost:${port}`,
    browserName: 'chromium',
    viewport: { width: 1440, height: 900 },
    locale: 'de-DE',
    timezoneId: 'Europe/Berlin',
    // Schritt 10 · B: Die Tests laufen ohne Bewegung (wie „weniger Bewegung“ in Windows) – schneller und
    // immer gleich. Dass es Bewegung gibt und dass sie sich abschalten lässt, prüft gestaltung.spec.ts.
    contextOptions: { reducedMotion: 'reduce' },
    launchOptions: eigenerChrome ? { executablePath: eigenerChrome } : {},
  },
  webServer: {
    command: 'npm run vorschau',
    url: `http://localhost:${port}`,
    reuseExistingServer: true,
    timeout: 60_000,
  },
});
