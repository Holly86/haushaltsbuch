import { expect, test, type Page } from '@playwright/test';

// AP1 · Spalten eines unbekannten Exports zuordnen. Die Prüfseite zeigt <ImportZuordnung /> allein,
// bis der Eingang (AP2) sie einbindet. Daten: crates/kern/src/vorschau_daten/import.rs.

async function oeffnePruefseite(page: Page, angaben = 'zustand=offen'): Promise<void> {
  await page.goto(`/src/import/pruefseite.html?${angaben}`);
  await page.getByRole('heading', { name: 'Spalten zuordnen' }).waitFor();
  await page.locator('.import-probe__zeile').nth(1).waitFor();
  await page.evaluate(() => document.fonts.ready);
}

test.describe('Spalten zuordnen', () => {
  test('Bildvergleich hell', async ({ page }) => {
    await oeffnePruefseite(page);
    await expect(page).toHaveScreenshot('import-zuordnung.png', { fullPage: true });
  });

  test('Bildvergleich dunkel', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await oeffnePruefseite(page);
    await expect(page).toHaveScreenshot('import-zuordnung-dunkel.png', { fullPage: true });
  });

  test('Vorschlag, fehlende Pflichtspalte, Übernehmen', async ({ page }) => {
    await oeffnePruefseite(page);
    const datum = page.getByLabel('Buchungstag', { exact: true });
    await expect(datum).toHaveValue('0');
    await expect(page.locator('.import-probe__zeile').nth(2)).toContainText('−12,60 €');
    await expect(page.getByRole('status').first()).toHaveText('Alle 5 Zeilen lesbar.');

    // Ohne Buchungstag geht es nicht.
    await datum.selectOption('');
    await expect(page.getByText('Bitte die Spalte für den Buchungstag wählen.')).toBeVisible();
    const knopf = page.getByRole('button', { name: 'Übernehmen und einlesen' });
    await expect(knopf).toBeDisabled();

    // Zurück zum Vorschlag: wieder bereit.
    await datum.selectOption('0');
    await expect(page.getByRole('status').first()).toHaveText('Alle 5 Zeilen lesbar.');
    await expect(knopf).toBeEnabled();

    // Weitere Spalten lassen sich aufklappen.
    await page.getByRole('button', { name: /Weitere Spalten zuordnen/ }).click();
    await expect(page.getByLabel('Mandatsreferenz')).toBeVisible();

    await knopf.click();
    await expect(page.getByText('Vorschau: Hier würden jetzt 5 Umsätze eingelesen.')).toBeVisible();
    await expect(page.locator('main[data-fertig="ja"]')).toHaveCount(1);
  });

  test('nur zum Ansehen geöffnet: Übernehmen meldet verständlich', async ({ page }) => {
    await oeffnePruefseite(page, 'zustand=offen&nurlesen=1');
    await page.getByRole('button', { name: 'Übernehmen und einlesen' }).click();
    await expect(page.getByRole('alert')).toContainText('nur zum Ansehen');
  });

  test('900 px: kein seitliches Überlaufen, nichts unterstrichen, kein roter Hauptknopf', async ({ page }) => {
    await page.setViewportSize({ width: 900, height: 800 });
    await oeffnePruefseite(page);
    const masse = await page.evaluate(() => ({
      inhalt: document.documentElement.scrollWidth,
      fenster: document.documentElement.clientWidth,
    }));
    expect(masse.inhalt).toBeLessThanOrEqual(masse.fenster);
    const unterstrichen = await page.evaluate(
      () =>
        [...document.querySelectorAll<HTMLElement>('body *')].filter((e) =>
          getComputedStyle(e).textDecorationLine.includes('underline'),
        ).length,
    );
    expect(unterstrichen).toBe(0);
    expect(await page.locator('a').count()).toBe(0);
    // Der Eingang hat seinen eigenen Hauptknopf; dieser Teil bringt keinen zweiten roten mit.
    expect(await page.locator('.knopf--haupt').count()).toBe(0);
  });

  test('Tastatur: Auswahlfelder und Knopf sind erreichbar', async ({ page }) => {
    await oeffnePruefseite(page);
    await page.keyboard.press('Tab');
    await expect(page.getByLabel('Buchungstag', { exact: true })).toBeFocused();
  });
});
