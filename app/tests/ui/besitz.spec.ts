import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffneSeite, unterseite } from './hilfen';

// P4 · Besitz (Gegenstände, Belege, Energie) und die Suche über alles (Strg K).
// Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json).

async function oeffneBesitz(page: Page, reiter = 'gegenstaende') {
  await oeffneSeite(page, `besitz&reiter=${reiter}`);
  if (reiter === 'gegenstaende') await page.locator('[data-gegenstand-zeile]').first().waitFor();
  if (reiter === 'belege') await page.locator('[data-beleg-zeile]').first().waitFor();
  if (reiter === 'energie') await page.locator('section[data-zaehler]').first().waitFor();
}

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

test.describe('Bildvergleich Besitz', () => {
  test('besitz', async ({ page }) => {
    await oeffneBesitz(page);
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('besitz.png', { fullPage: true });
  });

  test('besitz-panel', async ({ page }) => {
    await oeffneBesitz(page);
    await page.getByRole('button', { name: /^Wasserkocher/ }).click();
    await page.locator('[data-seitenpanel] [data-frist]').first().waitFor();
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('besitz-panel.png', { fullPage: true });
  });

  test('energie', async ({ page }) => {
    await oeffneBesitz(page, 'energie');
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('energie.png', { fullPage: true });
  });

  test('suche', async ({ page }) => {
    await oeffneSeite(page, 'start');
    await page.keyboard.press('Control+k');
    await page.getByRole('combobox', { name: 'Suchbegriff' }).fill('wasser');
    await page.locator('.suche__treffer').first().waitFor();
    await expect(page.locator('.suche__gruppe')).toHaveText(['Seiten', 'Buchungen', 'Gegenstände', 'Dokumente']);
    await expect(page).toHaveScreenshot('suche.png');
  });
});

test('Gegenstände: Liste wie im Mockup, Fristen mit Rechenweg, Zahlung als Sprung', async ({ page }) => {
  await oeffneBesitz(page);
  const zeilen = page.locator('[data-gegenstand-zeile]');
  // Sieben Gegenstände: Seit Schritt 9 steht der zurückgegebene Stabmixer dabei.
  await expect(zeilen).toHaveCount(7);
  await expect(zeilen.nth(3)).toContainText('Stabmixer');
  await expect(zeilen.nth(3)).toContainText('zurückgegeben');
  await expect(zeilen.nth(1)).toContainText('Rückgabe bis 04.12. · noch 4 Tage');
  await expect(zeilen.nth(1).locator('.pille')).toHaveClass(/pille--achtung/);
  // Der Satz zu den Fristen steht hinter dem „?“.
  await page.getByRole('button', { name: 'Erklärung: Fristen' }).click();
  await expect(page.getByText('7 Gegenstände · Fristen erscheinen 30 Tage vorher')).toBeVisible();
  await page.keyboard.press('Escape');
  await zeilen.nth(1).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.locator('[data-frist]')).toHaveCount(4);
  await panel.getByText('Wie gerechnet?').click();
  await expect(panel.getByText('+ 14 Tage → 04.12.2026')).toBeVisible();
  await expect(panel.getByRole('button', { name: 'Garantieschein (PDF) →' })).toBeVisible();
  await expect(panel.getByRole('button', { name: 'Rückgabe vormerken' })).toHaveClass(/knopf--dunkel/);
  // Sprung zur Zahlung: Geld › Buchungen mit der Buchung im Seitenpanel.
  await panel.getByRole('button', { name: 'Zahlung 20.11. →' }).click();
  await expect(unterseite(page, 'Buchungen')).toHaveAttribute('aria-current', 'page');
  // Esc schließt das Panel, Fokus zurück auf die Zeile.
  await oeffneBesitz(page);
  await zeilen.nth(0).click();
  await expect(page.locator('[data-seitenpanel]')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-seitenpanel]')).toHaveCount(0);
  await expect(zeilen.nth(0)).toBeFocused();
});

test('Mängel-Schreiben: Beschreibung rein, Entwurf mit Fakten raus', async ({ page }) => {
  await oeffneBesitz(page);
  await page.getByRole('button', { name: /^Sofa Lindholm/ }).click();
  const panel = page.locator('[data-seitenpanel]');
  await panel.getByRole('button', { name: 'Mängel-Schreiben entwerfen' }).click();
  await panel.getByLabel('Was ist kaputt? Seit wann?').fill('Die Naht an der Armlehne ist gerissen.');
  await panel.getByRole('button', { name: 'Entwurf erstellen' }).click();
  const entwurf = panel.locator('[data-schreiben] textarea');
  await expect(entwurf).toHaveValue(/Die Naht an der Armlehne ist gerissen\./);
  await expect(entwurf).toHaveValue(/gekauft am 23\.11\.2026/);
  await expect(panel.locator('[data-schreiben]')).toContainText('verschickt nichts');
});

test('Gegenstände: nach Name, Preis und Frist sortierbar', async ({ page }) => {
  await oeffneBesitz(page);
  const namen = page.locator('[data-gegenstand-zeile] .tabellenzeile__name');
  await page.getByRole('button', { name: /^Nächste Frist/ }).click();
  await expect(page.getByRole('columnheader', { name: /Nächste Frist/ })).toHaveAttribute('aria-sort', 'ascending');
  // Früheste offene Frist zuerst: Rückgabe Wasserkocher (04.12.2026), dann Kopfhörer (08.12.2026).
  await expect(namen.nth(0)).toHaveText('Wasserkocher');
  await expect(namen.nth(1)).toHaveText('Kopfhörer Funk');
  await page.getByRole('button', { name: /^Gegenstand/ }).click();
  await expect(namen.nth(0)).toHaveText('Kaffeemaschine');
  await page.getByRole('button', { name: /^Preis/ }).click();
  await page.getByRole('button', { name: /^Preis/ }).click();
  await expect(page.getByRole('columnheader', { name: /Preis/ })).toHaveAttribute('aria-sort', 'descending');
  await expect(namen.nth(0)).toHaveText('Sofa Lindholm 3-Sitzer');
});

test('Belege: Filter nach Art, Jahr in der Kopfleiste und Volltext', async ({ page }) => {
  await oeffneBesitz(page, 'belege');
  await expect(page.locator('[data-beleg-zeile]')).toHaveCount(3);
  await expect(page.locator('#kopf-kontext').getByLabel('Jahr')).toBeVisible();
  await page.getByLabel('Art', { exact: true }).selectOption({ label: 'Garantieschein' });
  await expect(page.locator('[data-beleg-zeile]')).toHaveCount(1);
  await page.getByLabel('Art', { exact: true }).selectOption({ label: 'Alle Arten' });
  await page.getByLabel('Im Text suchen').fill('Visitenkarten');
  await expect(page.locator('[data-beleg-zeile]')).toHaveCount(1);
  await page.locator('[data-beleg-zeile]').first().click();
  await expect(page.locator('[data-seitenpanel] .bz-text')).toContainText('500 Visitenkarten');
});

test('Energie: Hochrechnung als Kennzahl mit Rechenweg und Annahmen', async ({ page }) => {
  await oeffneBesitz(page, 'energie');
  const zahlen = await kennzahlen(page);
  const schluessel = Object.keys(zahlen).find((k) => k.startsWith('energie_ergebnis:'));
  expect(schluessel).toBeTruthy();
  // Gleiche Zahl = gleicher Wert (groß und im Rechenweg).
  const werte = zahlen[schluessel ?? ''] ?? [];
  expect(werte.length).toBeGreaterThan(1);
  expect(new Set(werte).size).toBe(1);
  expect(werte[0]).toBe('etwa 48 €');
  await expect(page.getByText('Voraussichtliche Erstattung').first()).toBeVisible();
  await expect(page.getByText(/Jahreszeiten sind nicht berücksichtigt/)).toBeVisible();
  await expect(page.getByText('im Rahmen (4 %)').first()).toBeVisible();
  // Der Wert öffnet den Rechenweg im Dialog; dort steht dieselbe Zahl.
  await page.getByRole('button', { name: /Voraussichtliche Erstattung: etwa 48 €/ }).click();
  const dialog = page.locator('[data-seitenpanel]');
  await expect(dialog).toContainText('Arbeitspreis');
  const imDialog = await kennzahlen(page);
  expect(new Set(imDialog[schluessel ?? ''])).toEqual(new Set(['etwa 48 €']));
  await page.keyboard.press('Escape');
  // Zugeklappt zeigt der Zähler Ergebnis, Bewertung und „vorläufig“ in der Kopfzeile.
  const zaehler = page.locator('section[data-zaehler]').first();
  await zaehler.locator('.abschnitt__knopf').click();
  await expect(zaehler.locator('.abschnitt__knopf')).toContainText('etwa 48 €');
  await expect(zaehler.locator('.abschnitt__knopf')).toContainText('im Rahmen (4 %)');
  await expect(zaehler.locator('.abschnitt__knopf')).toContainText('vorläufig');
});

test('Suche: Tastatur wählt, Enter springt zum Gegenstand, Esc schließt', async ({ page }) => {
  await oeffneSeite(page, 'start');
  await page.getByRole('button', { name: 'Suchen oder fragen · Strg K' }).click();
  const feld = page.getByRole('combobox', { name: 'Suchbegriff' });
  await expect(feld).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-suche]')).toHaveCount(0);

  await page.keyboard.press('Control+k');
  await feld.fill('möbelhaus');
  await expect(page.locator('.suche__treffer').first()).toContainText('Sofa Lindholm 3-Sitzer');
  await expect(page.locator('.suche__treffer').first()).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-suche]')).toHaveCount(0);
  await expect(page.locator('[data-seitenpanel]')).toContainText('Möbelhaus Nordwerk');

  // Pfeile wandern durch alle Gruppen; ohne Treffer ein Satz.
  await page.keyboard.press('Control+k');
  await feld.fill('strom');
  await page.locator('.suche__treffer').first().waitFor();
  await page.keyboard.press('ArrowDown');
  await expect(page.locator('.suche__treffer').nth(1)).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('ArrowUp');
  await expect(page.locator('.suche__treffer').first()).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('Enter');
  await expect(page.locator('section[data-zaehler]').first()).toBeVisible();
  await page.keyboard.press('Control+k');
  await feld.fill('Quokka');
  await expect(page.getByText('Nichts gefunden zu „Quokka“.')).toBeVisible();
});

test('Schmales Fenster: Besitz, Panel und Energie ohne seitliches Überlaufen', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 900 });
  await oeffneBesitz(page);
  await ohneUeberlauf(page, 'Gegenstände');
  await page.locator('[data-gegenstand-zeile]').first().click();
  await ohneUeberlauf(page, 'Gegenstand mit Panel');
  await oeffneBesitz(page, 'energie');
  await ohneUeberlauf(page, 'Energie');
  await oeffneBesitz(page, 'belege');
  await ohneUeberlauf(page, 'Belege');
});
