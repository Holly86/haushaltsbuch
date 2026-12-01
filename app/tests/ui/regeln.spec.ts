import { expect, test, type Page } from '@playwright/test';
import { ALLE_SEITEN, kennzahlen, oeffne, oeffneSeite } from './hilfen';

test('gleiche Zahl = gleicher Wert (Start, Konten, Seitenpanel)', async ({ page }) => {
  const alle: Record<string, Set<string>> = {};
  const merken = (gefunden: Record<string, string[]>) => {
    for (const [name, texte] of Object.entries(gefunden)) {
      const menge = (alle[name] ??= new Set());
      texte.forEach((text) => menge.add(text));
    }
  };

  // Start, dazu das Seitenpanel jeder Kennzahl
  await oeffneSeite(page, 'start');
  const start = await kennzahlen(page);
  merken(start);
  const rechenwegKnoepfe = page.getByRole('button', { name: 'Wie gerechnet?' });
  for (let i = 0; i < (await rechenwegKnoepfe.count()); i++) {
    await rechenwegKnoepfe.nth(i).click();
    await page.locator('[data-seitenpanel]').waitFor();
    merken(await kennzahlen(page));
    await page.keyboard.press('Escape');
    await expect(page.locator('[data-seitenpanel]')).toHaveCount(0);
  }

  // Konten, dazu das Seitenpanel jedes Kontos
  await oeffneSeite(page, 'konten');
  const konten = await kennzahlen(page);
  merken(konten);
  const zeilen = page.locator('[data-konto-zeile]');
  const anzahl = await zeilen.count();
  expect(anzahl).toBeGreaterThan(0);
  for (let i = 0; i < anzahl; i++) {
    await zeilen.nth(i).click();
    await page.locator('[data-seitenpanel]').waitFor();
    merken(await kennzahlen(page));
    await page.keyboard.press('Escape');
    await expect(page.locator('[data-seitenpanel]')).toHaveCount(0);
  }

  expect(Object.keys(alle).length).toBeGreaterThan(anzahl);
  for (const [name, texte] of Object.entries(alle)) {
    expect([...texte], `Kennzahl „${name}“ hat überall denselben Text`).toHaveLength(1);
    expect([...texte][0]).not.toBe('');
  }

  // Die Summe auf Start ist die Summenzeile in Konten.
  expect(start['auf_allen_konten']?.[0]).toBeTruthy();
  expect(konten['auf_allen_konten']?.[0]).toBe(start['auf_allen_konten']?.[0]);
  await expect(page.locator('.tabelle__summe [data-kennzahl]')).toHaveText(start['auf_allen_konten']?.[0] ?? '');
});

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

test('bei 900 px Breite läuft keine Seite seitlich über', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 800 });
  for (const seite of ALLE_SEITEN) {
    await oeffneSeite(page, seite);
    await ohneUeberlauf(page, seite);
  }
  // Konten mit offenem Seitenpanel
  await oeffneSeite(page, 'konten');
  await page.locator('[data-konto-zeile]').first().click();
  await page.locator('[data-seitenpanel]').waitFor();
  await ohneUeberlauf(page, 'konten mit Panel');
  // Start mit offenem Rechenweg
  await oeffneSeite(page, 'start');
  await page.getByRole('button', { name: 'Wie gerechnet?' }).first().click();
  await ohneUeberlauf(page, 'start mit Panel');
  // Bildschirme vor dem Öffnen
  for (const zustand of ['gesperrt', 'fremd', 'neu']) {
    await oeffne(page, `zustand=${zustand}`);
    await ohneUeberlauf(page, zustand);
  }
});

test('im schmalen Fenster öffnet ☰ die Seitenleiste über der Seite; eine Wahl schließt sie wieder', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 800 });
  await oeffneSeite(page, 'start');
  const leiste = page.getByRole('navigation', { name: 'Bereiche' });
  await expect(leiste).toHaveCount(0);
  await page.getByRole('button', { name: 'Menü ausklappen' }).click();
  await expect(leiste).toBeVisible();
  await leiste.locator('[data-gruppe="geld"]').click();
  await leiste.getByRole('button', { name: 'Buchungen', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Buchungen' })).toBeVisible();
  await expect(leiste).toHaveCount(0);
});

test('keine unterstrichenen Texte, höchstens ein roter Hauptknopf je Seite', async ({ page }) => {
  const pruefen = async (was: string) => {
    const unterstrichen = await page.evaluate(() =>
      [...document.querySelectorAll<HTMLElement>('body *')]
        .filter((element) => element.getClientRects().length > 0)
        .filter((element) => getComputedStyle(element).textDecorationLine.includes('underline'))
        .map((element) => element.outerHTML.slice(0, 80)),
    );
    expect(unterstrichen, `${was}: nichts Unterstrichenes`).toEqual([]);
    expect(await page.locator('a').count(), `${was}: keine Textlinks`).toBe(0);
    const hauptknoepfe = await page.locator('.knopf--haupt:visible').count();
    expect(hauptknoepfe, `${was}: höchstens ein Hauptknopf`).toBeLessThanOrEqual(1);
  };

  for (const seite of ALLE_SEITEN) {
    await oeffneSeite(page, seite);
    await pruefen(seite);
  }
  await oeffneSeite(page, 'konten');
  await page.locator('[data-konto-zeile]').first().click();
  await pruefen('konten mit Panel');
  for (const zustand of ['gesperrt', 'fremd', 'neu']) {
    await oeffne(page, `zustand=${zustand}`);
    await pruefen(zustand);
  }
});

test('Platzhalterseiten sind ehrlich und zeigen keine Zahlen', async ({ page }) => {
  // Schritt 3 (S1): Steuern hat Inhalt. Geprüft wird jede Seite, die noch Platzhalter ist.
  for (const seite of ALLE_SEITEN) {
    await oeffneSeite(page, seite);
    if ((await page.getByText('Dieser Bereich kommt in einem späteren Schritt.').count()) === 0) continue;
    await expect(page.locator('[data-kennzahl]')).toHaveCount(0);
  }
});
