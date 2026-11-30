import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffneSeite } from './hilfen';

// P3 · Verträge und Wächter. Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json).

async function oeffneVertraege(page: Page) {
  await oeffneSeite(page, 'vertraege');
  await page.locator('[data-vertragsliste]').waitFor();
  await page.locator('[data-vertrag-kopf]').waitFor();
}

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

test.describe('Bildvergleich Verträge', () => {
  test('vertraege', async ({ page }) => {
    await oeffneVertraege(page);
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('vertraege.png', { fullPage: true });
  });

  test('vertrag-panel', async ({ page }) => {
    await oeffneVertraege(page);
    await page.getByRole('button', { name: /^Mobilfunk/ }).click();
    await expect(page.locator('[data-vertrag-kopf]')).toContainText('Mobilfunk · Mobilfunk Anbieter');
    await page.getByRole('button', { name: /Unterschied/ }).click();
    await page.locator('aside[data-seitenpanel]').waitFor();
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('vertrag-panel.png');
  });

  test('waechter-schreiben', async ({ page }) => {
    await oeffneVertraege(page);
    await page.getByRole('tab', { name: 'Wächter' }).click();
    const preis = page.locator('[data-hinweis="preis"]');
    await expect(preis).toContainText('+5,00 € je Monat, +60,00 € im Jahr');
    await preis.getByRole('button', { name: 'Schreiben entwerfen' }).click();
    await page.locator('[data-schreiben]').waitFor();
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('waechter-schreiben.png');
  });
});

test('Liste nach Art mit Belastung; gleiche Zahl = gleicher Wert', async ({ page }) => {
  await oeffneVertraege(page);
  const liste = page.locator('[data-vertragsliste]');
  await expect(liste).toContainText('Kredite und Ratenkäufe');
  await expect(liste).toContainText('Versicherungen');
  await expect(liste).toContainText('Abos und Verträge');
  await expect(liste).toContainText('Beendet');
  await expect(liste.getByRole('button', { name: /^Mobilfunk/ })).toContainText('+60,00 € im Jahr');

  // Jede Kennzahl hat überall denselben Text – auch im Rechenweg.
  const alle: Record<string, Set<string>> = {};
  const merken = (gefunden: Record<string, string[]>) => {
    for (const [name, texte] of Object.entries(gefunden)) {
      const menge = (alle[name] ??= new Set());
      texte.forEach((text) => menge.add(text));
    }
  };
  merken(await kennzahlen(page));
  await page.getByRole('button', { name: 'Wie gerechnet?' }).nth(1).click();
  await page.locator('aside[data-seitenpanel]').waitFor();
  merken(await kennzahlen(page));
  expect(Object.keys(alle)).toContain('vertraege_jahresbelastung');
  for (const [name, texte] of Object.entries(alle)) {
    expect([...texte], `Kennzahl ${name}`).toHaveLength(1);
  }
  // Esc schließt das Panel.
  await page.keyboard.press('Escape');
  await expect(page.locator('aside[data-seitenpanel]')).toHaveCount(0);
});

test('Autokredit: Tilgungsplan, Varianten und Fristen', async ({ page }) => {
  await oeffneVertraege(page);
  const kopf = page.locator('[data-vertrag-kopf]');
  await expect(kopf).toContainText('Autokredit · Autobank Muster');
  await expect(kopf).toContainText('Restschuld');
  await expect(kopf).toContainText('Geprüft gegen den Vertrag');
  const plan = page.locator('[data-tilgungsplan]');
  await expect(plan.locator('tbody tr')).toHaveCount(6);
  await plan.getByRole('button', { name: 'Alle 59 Raten zeigen' }).click();
  await expect(plan.locator('tbody tr')).toHaveCount(59);
  const varianten = page.locator('[data-varianten]');
  await expect(varianten.locator('[data-variante="sondertilgen"]')).toContainText('lohnt sich');
  await expect(varianten).toContainText('solange die Wechselkosten unter');
  // In der Vorschau wird nicht neu gerechnet – das sagt sie ehrlich.
  await varianten.getByLabel('Sondertilgung in €').fill('2.000,00');
  await varianten.getByRole('button', { name: 'Neu rechnen' }).click();
  await expect(varianten.getByRole('alert')).toContainText('Neu gerechnet wird nur im Programm');

  await page.getByRole('button', { name: /^Kfz-Versicherung/ }).click();
  await expect(page.locator('[data-fristen]')).toContainText('Kündigung zum 31.12.2026 bis 30.11.2026 möglich');
});

test('Vertrag anlegen: Formular im Seitenpanel, Liste bleibt sichtbar', async ({ page }) => {
  await oeffneVertraege(page);
  await page.getByRole('button', { name: 'Vertrag anlegen' }).click();
  const panel = page.locator('aside[data-seitenpanel]');
  await expect(panel).toContainText('Neuer Vertrag');
  await expect(page.locator('[data-vertragsliste]')).toBeVisible();
  await panel.getByLabel('Name').fill('Streaming');
  await panel.getByLabel('Betrag je Zahlung in €').fill('17,99');
  await panel.getByRole('button', { name: 'Speichern' }).click();
  await expect(panel.locator('[data-meldung="gut"]')).toContainText('Vorschau');
});

test('Wächter und Erstattungen; schmales Fenster ohne Überlauf', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 900 });
  await oeffneVertraege(page);
  await ohneUeberlauf(page, 'Verträge');
  await page.getByRole('tab', { name: 'Wächter' }).click();
  const waechter = page.locator('[data-waechter]');
  await expect(waechter.locator('[data-hinweis]')).toHaveCount(2);
  await expect(waechter.locator('[data-hinweis="neue_lastschrift"]')).toContainText('Fitnessstudio Hafenkante');
  await expect(waechter.locator('[data-hinweis="neue_lastschrift"]')).toContainText('bis 21.01.2027');
  await ohneUeberlauf(page, 'Wächter');
  await page.getByRole('tab', { name: 'Erstattungen' }).click();
  await expect(page.locator('[data-erstattungen]')).toContainText('Rücksendung Wasserkocher');
  await expect(page.locator('[data-erstattungen]')).toContainText('39,95 €');
  await ohneUeberlauf(page, 'Erstattungen');
});
