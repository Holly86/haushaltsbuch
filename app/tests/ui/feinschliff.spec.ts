import { expect, test, type Page } from '@playwright/test';
import { oeffneSeite } from './hilfen';

// Schritt 6 · R4 Feinschliff aus dem UI/UX-Review: Seitenleiste (eine Gruppe, Fokus, Bildlaufbalken)
// und leere Zustände in Plan › Ziele. Daten: Beispielhaushalt; für leere Zustände abgewandelt.

const leiste = (page: Page) => page.getByRole('navigation', { name: 'Bereiche' });

async function offeneGruppen(page: Page): Promise<string[]> {
  return leiste(page)
    .locator('[data-gruppe][aria-expanded="true"]')
    .evaluateAll((liste) => liste.map((e) => (e as HTMLElement).dataset.gruppe ?? ''));
}

test('Seitenleiste: standardmäßig nur die Gruppe der offenen Seite aufgeklappt', async ({ page }) => {
  await oeffneSeite(page, 'plan&reiter=ziele');
  expect(await offeneGruppen(page)).toEqual(['plan']);
  // Zum Nachsehen eine andere Gruppe öffnen: geht, bis man woanders hinspringt.
  await leiste(page).locator('[data-gruppe="vertraege"]').click();
  expect(await offeneGruppen(page)).toEqual(['plan', 'vertraege']);
  await leiste(page).getByRole('button', { name: 'Rücklagen', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Rücklagen' })).toBeVisible();
  expect(await offeneGruppen(page)).toEqual(['plan']);
  await leiste(page).locator('[data-gruppe="steuern"]').click();
  await leiste(page).getByRole('button', { name: 'Betriebe', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Betriebe' })).toBeVisible();
  expect(await offeneGruppen(page)).toEqual(['steuern']);
});

test('Seitenleiste: „Gruppen offen lassen“ im Dialog Darstellung gilt sofort und bleibt auf diesem PC', async ({ page }) => {
  await oeffneSeite(page, 'plan&reiter=ziele');
  await page.getByRole('button', { name: 'Haushaltsmenü' }).click();
  await page.getByRole('menuitem', { name: 'Darstellung …' }).click();
  const dialog = page.getByRole('dialog', { name: 'Darstellung auf diesem PC' });
  const wahl = dialog.locator('[data-darstellung="leiste"]');
  await expect(wahl.getByRole('radio', { name: 'Nur die offene Gruppe' })).toBeChecked();
  await wahl.getByRole('radio', { name: 'Gruppen offen lassen' }).check();
  await expect(wahl).toContainText('Aufgeklappte Gruppen bleiben offen');
  await page.keyboard.press('Escape');
  await leiste(page).locator('[data-gruppe="vertraege"]').click();
  await leiste(page).getByRole('button', { name: 'Rücklagen', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Rücklagen' })).toBeVisible();
  expect(await offeneGruppen(page)).toEqual(['plan', 'vertraege']);
  expect(await page.evaluate(() => localStorage.getItem('hhb-leiste-eine-gruppe'))).toBe('0');
  // „Standard wiederherstellen“ schaltet auch die Leiste zurück.
  await page.getByRole('button', { name: 'Haushaltsmenü' }).click();
  await page.getByRole('menuitem', { name: 'Darstellung …' }).click();
  await dialog.getByRole('button', { name: /Standard wiederherstellen/ }).click();
  await expect(wahl.getByRole('radio', { name: 'Nur die offene Gruppe' })).toBeChecked();
  await page.keyboard.press('Escape');
  expect(await offeneGruppen(page)).toEqual(['plan']);
});

test('Seitenleiste: kein Fokusrahmen nach Mausklick, mit der Tastatur schon; Bildlaufbalken schmal', async ({ page }) => {
  await oeffneSeite(page, 'plan&reiter=ziele');
  await leiste(page).getByRole('button', { name: 'Rücklagen', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Rücklagen' })).toBeVisible();
  const aktiv = leiste(page).locator('[aria-current="page"]');
  await expect(aktiv).toHaveText('Rücklagen');
  await expect(aktiv).not.toBeFocused();
  expect(await aktiv.evaluate((e) => getComputedStyle(e).outlineStyle)).toBe('none');
  // Tastatur: Fokus bleibt auf dem Knopf und ist sichtbar.
  await leiste(page).getByRole('button', { name: 'Monatsblatt', exact: true }).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { level: 1, name: 'Monatsblatt' })).toBeVisible();
  const knopf = leiste(page).getByRole('button', { name: 'Monatsblatt', exact: true });
  await expect(knopf).toBeFocused();
  expect(await knopf.evaluate((e) => e.matches(':focus-visible'))).toBe(true);
  const stil = await leiste(page).evaluate((e) => {
    const s = getComputedStyle(e);
    return { breite: s.scrollbarWidth, schema: s.colorScheme, seite: getComputedStyle(document.documentElement).colorScheme };
  });
  // Schritt 10 · B: Die Leiste ist nicht mehr immer dunkel – sie folgt hell/dunkel wie die Seite.
  expect(stil.breite).toBe('thin');
  expect(stil.schema).toBe(stil.seite);
});

/** Öffnet Plan › Ziele mit abgewandelter Notfallreserve aus den Vorschaudaten. */
async function zieleMit(page: Page, fall: 'ohne-ruecklage' | 'ohne-plan') {
  await page.route('**/vorschau-daten.json', async (route) => {
    const antwort = await route.fetch();
    const daten = await antwort.json();
    const notfall = daten.planen.ziele.notfall;
    if (fall === 'ohne-ruecklage') {
      // So liefert der Kern es ohne Rücklage der Art „Notfall“.
      notfall.reserve.rechenweg = [];
      notfall.reserve.betrag = { cent: 0, negativ: false, text: '0,00 €' };
      notfall.reichweite = '0,0 Monate';
      notfall.hinweis =
        'Noch keine Rücklage der Art „Notfall“. Legen Sie unter „Rücklagen“ eine an – dann steht hier, wie lange sie reicht.';
    } else {
      notfall.reichweite = '';
      notfall.ziel = '';
      notfall.zustand = 'neutral';
      notfall.hinweis = 'Im Plan stehen noch keine festen Ausgaben – ohne sie lässt sich keine Reichweite rechnen.';
    }
    await route.fulfill({ response: antwort, json: daten });
  });
  await oeffneSeite(page, 'plan&reiter=ziele');
  await page.locator('[data-notfall]').waitFor();
}

test('Ziele: ohne Rücklage für Notfälle eine ruhige Kachel mit einem Satz und „Rücklage anlegen →“', async ({ page }) => {
  await zieleMit(page, 'ohne-ruecklage');
  const kachel = page.locator('[data-notfall="leer"]');
  await expect(kachel).toHaveText(/^Notfallreserve\s*Noch keine Rücklage für Notfälle angelegt\.\s*Rücklage anlegen →$/);
  await expect(kachel).not.toContainText('–');
  await page.mouse.move(700, 895);
  // Kleines Bild: wenige abweichend geglättete Schriftpixel auf dem Prüfrechner sind schon 1 %.
  await expect(kachel).toHaveScreenshot('ziele-ohne-ruecklage.png', { maxDiffPixelRatio: 0.02 });
  await kachel.getByRole('button', { name: 'Rücklage anlegen →' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Rücklagen' })).toBeVisible();
});

test('Ziele: Rücklage da, aber noch kein Plan – Betrag mit Rechenweg, Satz aus dem Kern, „Monatsblatt →“', async ({ page }) => {
  await zieleMit(page, 'ohne-plan');
  const kachel = page.locator('[data-notfall="ohne-plan"]');
  await expect(kachel.locator('[data-kennzahl="notfallreserve"]')).toHaveText('2.000,00 €');
  await expect(kachel).toContainText('Im Plan stehen noch keine festen Ausgaben');
  await kachel.locator('[data-kennzahl]').click();
  await expect(page.getByRole('dialog')).toContainText('Notfallreserve');
  await page.keyboard.press('Escape');
  await kachel.getByRole('button', { name: 'Monatsblatt →' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Monatsblatt' })).toBeVisible();
});
