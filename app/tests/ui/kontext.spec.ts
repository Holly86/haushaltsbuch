// Gemeinsamer Kontext in der Kopfleiste und die neuen Start-Kacheln. Nur Beispielhaushalt.
import { expect, test } from '@playwright/test';
import { gruppeOeffnen, oeffneSeite, unterseite, kopfPerson } from './hilfen';

test('Start: vier Kacheln – „Übrig laut Plan“ ist die Zahl aus dem Monatsblatt, Fristen öffnen eine Liste', async ({
  page,
}) => {
  await oeffneSeite(page, 'start');
  const kacheln = page.locator('.start__kennzahlen .kennzahl__titel');
  await expect(kacheln).toHaveText(['Auf allen Konten', 'Frei bis zum nächsten Eingang', 'Übrig laut Plan', 'Offene Fristen']);

  // Gleiche Zahl wie „Übrig laut Plan“ im Monatsblatt (gleicher Schlüssel).
  const uebrig = page.locator('.start__kennzahlen [data-kennzahl="plan:2026-11:uebrig:plan"]');
  const wert = await uebrig.innerText();
  await page.getByRole('button', { name: /^Übrig laut Plan: .* – Wie gerechnet\?$/ }).click();
  const weg = page.getByRole('dialog', { name: 'Übrig laut Plan – wie gerechnet?' });
  await expect(weg).toContainText('Einnahmen laut Plan');
  await expect(weg).toContainText('minus feste Ausgaben laut Plan');
  await page.keyboard.press('Escape');
  await gruppeOeffnen(page, 'plan');
  await unterseite(page, 'Monatsblatt').click();
  await expect(page.locator('[data-kennzahl="plan:2026-11:uebrig:plan"]').first()).toHaveText(wert);

  // Offene Fristen: Anzahl = Zeilen der Liste, früheste zuerst.
  await page.locator('[data-unterseite="start:"]').click();
  const fristen = page.locator('.start__kennzahlen [data-kennzahl="start:fristen"]');
  const anzahl = Number(await fristen.innerText());
  expect(anzahl).toBeGreaterThan(0);
  await page.getByRole('button', { name: /^Offene Fristen: \d+ – Wie gerechnet\?$/ }).click();
  const liste = page.getByRole('dialog', { name: 'Offene Fristen' });
  await expect(liste.locator('.start__frist')).toHaveCount(anzahl);
  await expect(liste).toContainText('Was braucht Aufmerksamkeit?');
});

test('Kontext: Monat aus Buchungen gilt im Monatsabschluss, Person aus Buchungen in der Steuermappe', async ({ page }) => {
  await oeffneSeite(page, 'geld&reiter=buchungen');
  const kopf = page.locator('#kopf-kontext');
  const zeitraum = kopf.getByLabel('Zeitraum');
  await expect(zeitraum.locator('option:checked')).toHaveText('November 2026');
  await kopf.getByRole('button', { name: 'Monat zurück' }).click();
  await expect(zeitraum.locator('option:checked')).toHaveText('Oktober 2026');
  await (await kopfPerson(page)).selectOption({ label: 'Lena' });
  await page.keyboard.press('Escape');

  await unterseite(page, 'Monatsabschluss').click();
  await expect(page.locator('#kopf-kontext [data-monat-titel]')).toHaveText('Oktober 2026');
  // Im Beispielhaushalt ist nichts Älteres offen: kein Hinweis.
  await expect(page.locator('[data-aelter-offen]')).toHaveCount(0);

  await gruppeOeffnen(page, 'steuern');
  await unterseite(page, 'Steuermappe').click();
  await expect(page.locator('#kopf-kontext').getByLabel('Person')).toHaveValue(/\d+/);
  await expect(page.locator('#kopf-kontext').getByLabel('Person').locator('option:checked')).toHaveText('Lena');
});

test('Kontext: Jahr aus der Steuermappe gilt in der Übergabe an WISO', async ({ page }) => {
  await oeffneSeite(page, 'steuern&reiter=steuermappe');
  const jahr = page.locator('#kopf-kontext').getByLabel('Jahr');
  const jahre = await jahr.locator('option').allInnerTexts();
  test.skip(jahre.length < 2, 'Beispielhaushalt hat nur ein Steuerjahr');
  const jetzt = await jahr.locator('option:checked').innerText();
  const anderes = jahre.find((j) => j !== jetzt);
  await jahr.selectOption({ label: anderes! });
  await unterseite(page, 'Übergabe an WISO').click();
  await expect(page.locator('#kopf-kontext').getByLabel('Jahr').locator('option:checked')).toHaveText(anderes!);
});
