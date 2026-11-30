import { expect, test } from '@playwright/test';
import { oeffne, oeffneSeite } from './hilfen';

// Bildvergleich: feste Größe 1440×900 (aus der Konfiguration), Animationen aus.
// Ausgangsbilder liegen in tests/ui/bilder. Neu erzeugen: npm run test:ui -- --update-snapshots=all

test.describe('Bildvergleich', () => {
  test('entsperren', async ({ page }) => {
    await oeffne(page, 'zustand=gesperrt');
    await expect(page).toHaveScreenshot('entsperren.png');
  });

  test('entsperren-fremd', async ({ page }) => {
    await oeffne(page, 'zustand=fremd');
    await expect(page).toHaveScreenshot('entsperren-fremd.png');
  });

  test('anlegen', async ({ page }) => {
    await oeffne(page, 'zustand=neu');
    await expect(page).toHaveScreenshot('anlegen.png');
  });

  test('start', async ({ page }) => {
    await oeffneSeite(page, 'start');
    await expect(page).toHaveScreenshot('start.png');
  });

  test('start-dunkel', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await oeffneSeite(page, 'start');
    await expect(page).toHaveScreenshot('start-dunkel.png');
  });

  test('start-900px', async ({ page }) => {
    await page.setViewportSize({ width: 900, height: 900 });
    await oeffneSeite(page, 'start');
    await expect(page).toHaveScreenshot('start-900px.png');
  });

  test('konten-mit-panel', async ({ page }) => {
    await oeffneSeite(page, 'konten');
    await page.locator('[data-konto-zeile]').nth(1).click();
    await page.locator('[data-seitenpanel]').waitFor();
    await page.mouse.move(700, 880);
    await expect(page).toHaveScreenshot('konten-mit-panel.png');
  });

  test('sicherung', async ({ page }) => {
    await oeffneSeite(page, 'sicherung');
    await expect(page).toHaveScreenshot('sicherung.png');
  });

  test('platzhalter', async ({ page }) => {
    // Verträge hat seit Schritt 2 (P3) Inhalt (eigene Bilder in vertraege.spec.ts); Steuern ist noch Platzhalter.
    await oeffneSeite(page, 'steuern');
    await expect(page).toHaveScreenshot('platzhalter.png');
  });
});
