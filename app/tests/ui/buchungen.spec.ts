import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffne } from './hilfen';

// AP3 · Geld › Buchungen und Einstellungen › Kategorien und Regeln.

async function buchungen(page: Page, breite = 1440): Promise<void> {
  await page.setViewportSize({ width: breite, height: 900 });
  await oeffne(page, 'zustand=offen&seite=geld&reiter=buchungen');
  await page.locator('[data-buchung-zeile]').first().waitFor();
  await page.locator('.bu-summen__zeile, [data-seitenpanel]').first().waitFor();
}

async function kategorienUndRegeln(page: Page): Promise<void> {
  await oeffne(page, 'zustand=offen&seite=einstellungen&reiter=kategorien-und-regeln');
  await page.locator('[data-kategorie-zeile]').first().waitFor();
}

function zeile(page: Page, name: string) {
  return page.locator('[data-buchung-zeile]').filter({ hasText: name }).first();
}

test.describe('Bildvergleich', () => {
  test('buchungen', async ({ page }) => {
    await buchungen(page);
    await page.mouse.move(700, 890);
    await expect(page).toHaveScreenshot('buchungen.png');
  });

  test('buchungen-panel', async ({ page }) => {
    await buchungen(page);
    await zeile(page, 'Elektro Brandt GmbH').click();
    await page.locator('[data-seitenpanel]').waitFor();
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.mouse.move(700, 890);
    await expect(page).toHaveScreenshot('buchungen-panel.png');
  });

  test('kategorien-und-regeln', async ({ page }) => {
    await kategorienUndRegeln(page);
    await expect(page).toHaveScreenshot('kategorien-und-regeln.png');
  });
});

test('Buchungen: Liste zeigt Kategorien, Umbuchungen und die Summenzeile', async ({ page }) => {
  await buchungen(page);
  await expect(page.getByRole('tab', { name: 'Buchungen' })).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByLabel('Zeitraum')).toHaveValue('2026-11');
  await expect(zeile(page, 'Elektro Brandt GmbH')).toContainText('Wohnen › Reparatur');
  await expect(zeile(page, 'Fitnessstudio Hafenkante').locator('.bu-pille--ohne')).toHaveText('ohne Kategorie');
  await expect(zeile(page, 'Umbuchung an Tagesgeld')).toContainText('Umbuchung');
  await expect(page.locator('.bu-fuss')).toContainText('43 von 86 Buchungen, davon 2 vorgemerkt');
  await expect(page.locator('.bu-fuss')).toContainText('Umbuchungen zwischen eigenen Konten zählen nicht mit.');
});

test('Buchungen: Klick auf eine Kategoriesumme filtert die Liste, nochmal Klick zeigt alle', async ({ page }) => {
  await buchungen(page);
  const summe = page.locator('.bu-summen__zeile').filter({ hasText: 'Lebensmittel' });
  const betrag = (await summe.locator('[data-kennzahl]').textContent()) ?? '';
  await summe.click();
  await expect(summe).toHaveAttribute('aria-pressed', 'true');
  const zeilen = page.locator('[data-buchung-zeile] .bu-pille');
  await expect(zeilen.first()).toContainText('Lebensmittel');
  for (const text of await zeilen.allTextContents()) {
    expect(text.startsWith('Lebensmittel')).toBe(true);
  }
  // Ausgaben der gefilterten Liste = Summe der Kategorie.
  await expect(page.locator('.bu-fuss [data-kennzahl^="ausgaben:"]')).toHaveText(betrag);
  await page.getByRole('button', { name: 'Alle zeigen' }).click();
  await expect(page.locator('.bu-fuss')).toContainText('43 von 86 Buchungen');
});

test('Buchungen: Monat zurück und vor', async ({ page }) => {
  await buchungen(page);
  await page.getByRole('button', { name: 'Vormonat' }).click();
  await expect(page.getByLabel('Zeitraum')).toHaveValue('2026-10');
  await expect(page.locator('.bu-fuss')).toContainText('43 von 86 Buchungen');
  await expect(page.locator('.karte__titel').filter({ hasText: 'Oktober 2026' })).toBeVisible();
  await page.getByRole('button', { name: 'Nächster Monat' }).click();
  await expect(page.getByLabel('Zeitraum')).toHaveValue('2026-11');
});

test('Buchungen: Seitenpanel zeigt Herkunft der Kategorie, Bearbeiten im Panel, Esc schließt', async ({ page }) => {
  await buchungen(page);
  await zeile(page, 'Elektro Brandt GmbH').click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Elektro Brandt GmbH');
  await expect(panel).toContainText('automatisch per Regel „Elektro Brandt“');
  await expect(panel).toContainText('−480,00 €');
  // Liste bleibt sichtbar.
  await expect(zeile(page, 'Elektro Brandt GmbH')).toHaveAttribute('aria-expanded', 'true');

  await panel.getByRole('button', { name: 'Kategorie ändern' }).click();
  await expect(panel.getByRole('combobox', { name: /^Kategorie/ })).toHaveValue(/\d+/);
  await expect(panel.getByText('Künftig immer so für „Elektro Brandt GmbH“')).toBeVisible();
  await panel.getByRole('button', { name: 'Speichern' }).click();
  await expect(panel.locator('[data-meldung="gut"]')).toContainText('Vorschau');

  await panel.getByRole('button', { name: 'Aufteilen' }).click();
  await expect(panel.getByLabel('Teil 1 · Betrag')).toBeVisible();
  await panel.getByText('Prozent', { exact: true }).click();
  await expect(panel.getByLabel('Teil 1 · Prozent')).toBeVisible();
  await panel.getByRole('button', { name: 'Abbrechen' }).click();

  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);
  await expect(zeile(page, 'Elektro Brandt GmbH')).toBeFocused();
});

test('Buchungen: Umbuchung zeigt ihr Gegenstück, Vorschlag lässt sich übernehmen', async ({ page }) => {
  await buchungen(page);
  await zeile(page, 'Umbuchung an Tagesgeld').click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('Gegenstück: Tagesgeld · 27.11.2026 · +300,00 €');
  await expect(panel.getByRole('button', { name: 'Lösen' })).toBeVisible();
  await page.keyboard.press('Escape');

  await zeile(page, 'Bäckerei Krume').click();
  await expect(panel).toContainText('Vorschlag aus früheren Buchungen');
  await expect(panel.getByRole('button', { name: 'Übernehmen' })).toBeVisible();
});

test('Buchungen: Einnahmen und Ausgaben zeigen ihren Rechenweg', async ({ page }) => {
  await buchungen(page);
  const knopf = page.locator('.bu-fuss [data-kennzahl^="einnahmen:"]');
  const text = (await knopf.textContent()) ?? '';
  await knopf.click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.locator('.rechenweg li')).not.toHaveCount(0);
  await expect(panel.locator('.rechenweg__ergebnis [data-kennzahl]')).toHaveText(text);
});

test('gleiche Zahl = gleicher Wert (Buchungen: Summen, Filter, Rechenweg)', async ({ page }) => {
  const alle: Record<string, Set<string>> = {};
  const merken = async () => {
    for (const [name, texte] of Object.entries(await kennzahlen(page))) {
      const menge = (alle[name] ??= new Set());
      texte.forEach((t) => menge.add(t));
    }
  };
  await buchungen(page);
  await merken();
  const summen = page.locator('.bu-summen__zeile');
  const anzahl = await summen.count();
  expect(anzahl).toBeGreaterThan(5);
  for (let i = 0; i < anzahl; i++) {
    await summen.nth(i).click();
    await expect(summen.nth(i)).toHaveAttribute('aria-pressed', 'true');
    await merken();
    await page.locator('.bu-fuss [data-kennzahl^="ausgaben:"]').click();
    await page.locator('[data-seitenpanel]').waitFor();
    await merken();
    await page.keyboard.press('Escape');
    await page.locator('.bu-summen__zeile').first().waitFor();
  }
  for (const [name, texte] of Object.entries(alle)) {
    expect([...texte], `Kennzahl „${name}“ hat überall denselben Text`).toHaveLength(1);
  }
  expect(Object.keys(alle).some((n) => n.startsWith('kategorie:'))).toBe(true);
});

test('Buchungen: bei 900 px kein seitliches Überlaufen, Panel unter der Liste', async ({ page }) => {
  await buchungen(page, 900);
  await zeile(page, 'Elektro Brandt GmbH').click();
  await page.locator('[data-seitenpanel]').waitFor();
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt).toBeLessThanOrEqual(masse.fenster);
});

test('Kategorien und Regeln: Kategorie und Regel im Seitenpanel, Löschen fragt mittig nach', async ({ page }) => {
  await kategorienUndRegeln(page);
  await expect(page.locator('[data-kategorie-zeile]').filter({ hasText: 'Wohnen' })).toContainText('Miete');
  await page.locator('[data-kategorie-zeile]').filter({ hasText: 'Wohnen' }).first().click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByRole('textbox', { name: 'Name', exact: true })).toHaveValue('Wohnen');
  await expect(panel.getByLabel('Name von Reparatur')).toBeVisible();
  await page.keyboard.press('Escape');

  const regel = page.locator('[data-regel-zeile]').filter({ hasText: 'Elektro Brandt' });
  await expect(regel).toContainText('1 Treffer');
  await regel.click();
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Regel ändern');
  await panel.getByRole('button', { name: 'Löschen' }).click();
  const frage = page.getByRole('dialog');
  await expect(frage).toContainText('Regel löschen?');
  await frage.getByRole('button', { name: 'Abbrechen' }).click();
  await expect(frage).toHaveCount(0);
  await expect(panel).toBeVisible();

  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: '+ Regel anlegen' }).click();
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Neue Regel');
});

test('Buchungen und Kategorien: keine Textlinks, nichts unterstrichen, höchstens ein roter Knopf', async ({ page }) => {
  const pruefen = async (was: string) => {
    const unterstrichen = await page.evaluate(() =>
      [...document.querySelectorAll<HTMLElement>('body *')]
        .filter((element) => element.getClientRects().length > 0)
        .filter((element) => getComputedStyle(element).textDecorationLine.includes('underline'))
        .map((element) => element.outerHTML.slice(0, 80)),
    );
    expect(unterstrichen, `${was}: nichts Unterstrichenes`).toEqual([]);
    expect(await page.locator('a').count(), `${was}: keine Textlinks`).toBe(0);
    expect(await page.locator('.knopf--haupt:visible').count(), `${was}: höchstens ein Hauptknopf`).toBeLessThanOrEqual(
      1,
    );
  };
  await buchungen(page);
  await pruefen('Buchungen');
  await zeile(page, 'Elektro Brandt GmbH').click();
  await pruefen('Buchungen mit Panel');
  await kategorienUndRegeln(page);
  await pruefen('Kategorien und Regeln');
  await page.locator('[data-kategorie-zeile]').first().click();
  await pruefen('Kategorie im Panel');
});
