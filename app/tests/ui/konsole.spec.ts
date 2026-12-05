// Review 4 · Konsolenfehler von React auf allen Seiten. React meldet ungültiges HTML (z. B. ein Knopf im
// Knopf: „<button> cannot be a descendant of <button>“), doppelte Schlüssel und Ähnliches nur in der
// Konsole – im Bild sieht man es nicht, Tastatur und Bildschirmleser leiden trotzdem. Geprüft wird jede
// Unterseite der Seitenleiste mit allen Abschnitten offen.
import { expect, test, type Page } from '@playwright/test';
import { HILFE, MENUE, teilKennung } from '../../src/bereiche';
import { oeffne } from './hilfen';

const UNTERSEITEN = [...MENUE.flatMap((g) => g.unterseiten), HILFE].map((u) => ({
  titel: u.titel,
  adresse: u.teil ? `${u.seite}&reiter=${teilKennung(u.teil)}` : u.seite,
}));

/** Fehler und Warnungen von React (und jede andere Fehlermeldung außer fehlenden Dateien der Vorschau). */
function sammeln(page: Page): string[] {
  const gefunden: string[] = [];
  page.on('console', (m) => {
    if (m.type() !== 'error' && m.type() !== 'warning') return;
    const text = m.text();
    if (text.startsWith('Failed to load resource')) return;
    gefunden.push(`${m.type()}: ${text.slice(0, 300)}`);
  });
  page.on('pageerror', (e) => gefunden.push(`Seitenfehler: ${e.message}`));
  return gefunden;
}

/** Öffnet jeden zugeklappten Abschnitt der Seite (auch verschachtelte), damit sein Inhalt gerendert wird. */
async function alleAbschnitteOeffnen(page: Page) {
  for (let runde = 0; runde < 4; runde++) {
    const zu = page.locator('main .abschnitt__knopf[aria-expanded="false"]');
    const anzahl = await zu.count();
    if (anzahl === 0) return;
    for (let i = anzahl - 1; i >= 0; i--) {
      await zu.nth(i).click();
    }
  }
}

for (const u of UNTERSEITEN) {
  test(`keine Konsolenfehler von React: ${u.titel}`, async ({ page }) => {
    const fehler = sammeln(page);
    await oeffne(page, `zustand=offen&seite=${u.adresse}`);
    await page.locator('.datenstand').waitFor();
    await page.waitForLoadState('networkidle');
    await alleAbschnitteOeffnen(page);
    await page.waitForTimeout(200);
    expect(fehler, u.titel).toEqual([]);
  });
}

test('keine Konsolenfehler von React: Vorschau mit späterem Engpass', async ({ page }) => {
  const fehler = sammeln(page);
  await oeffne(page, 'zustand=offen&seite=geld&reiter=vorschau&szenario=spaet');
  await page.locator('[data-engpass-spaeter]').first().waitFor();
  await alleAbschnitteOeffnen(page);
  expect(fehler).toEqual([]);
});
