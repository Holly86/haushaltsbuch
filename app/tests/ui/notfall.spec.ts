import { writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { expect, test, type Page, type TestInfo } from '@playwright/test';
import { oeffneSeite } from './hilfen';

// T5 · Notfallfassung und Betrieb. Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json).
// Die Ansichtsfassung ist eine echte, vom Kern verschlüsselte HTML-Datei aus erfundenen Daten
// (Schlüssel 'notfall_beispiel_html'); sie wird als Datei geöffnet und im Browser entschlüsselt.

const BEISPIEL_PASSPHRASE = 'beispielhaushalt';

async function oeffneSicherung(page: Page) {
  await oeffneSeite(page, 'sicherung');
  await page.locator('[data-notfall]').waitFor();
  await page.locator('[data-programmversion]').waitFor();
}

/** V6: Ansichtsfassung und Programmversion sind aufklappbare Abschnitte (zu beim ersten Öffnen). */
async function aufklappen(page: Page, merkmal: string) {
  const knopf = page.locator(`[${merkmal}] > .abschnitt__kopf > .abschnitt__knopf`);
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
}

/** Schreibt die Ansichtsfassung des Beispielhaushalts in eine Datei und öffnet sie ohne Server. */
async function oeffneAnsichtsfassung(page: Page, info: TestInfo): Promise<string[]> {
  const antwort = await page.request.get('/vorschau-daten.json');
  const daten = (await antwort.json()) as { notfall_beispiel_html: string };
  const pfad = info.outputPath('Haushaltsbuch-Ansicht.html');
  writeFileSync(pfad, daten.notfall_beispiel_html, 'utf-8');
  // Jede Anfrage, die nicht die Datei selbst ist, wäre ein Netzzugriff – es darf keine geben.
  const anfragen: string[] = [];
  page.on('request', (r) => {
    if (!r.url().startsWith('file:')) anfragen.push(r.url());
  });
  await page.goto(pathToFileURL(pfad).href);
  await expect(page.locator('body')).toHaveAttribute('data-ansicht', 'gesperrt');
  return anfragen;
}

async function entsperren(page: Page, passphrase: string) {
  await page.getByLabel('Passphrase des Haushalts').fill(passphrase);
  await page.getByRole('button', { name: 'Öffnen' }).click();
}

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

test('Daten und Sicherung zeigt Ansichtsfassung, Programmversion und Neuigkeiten', async ({ page }) => {
  await oeffneSicherung(page);
  const karte = page.locator('[data-notfall]');
  // Zugeklappt nennt die Kurzzeile schon den letzten Stand.
  await expect(karte.getByRole('button', { name: /^Ansichtsfassung/ }).first()).toContainText(
    'Zuletzt gespeichert: 30.11.2026 um 03:00 · Haushaltsbuch-Ansicht.html',
  );
  await aufklappen(page, 'data-notfall');
  await aufklappen(page, 'data-programmversion');
  await expect(karte).toContainText('Buchungen der letzten 12 Monate');
  await expect(karte.locator('[data-notfall-letzte]')).toHaveText('30.11.2026 um 03:00 · Haushaltsbuch-Ansicht.html');

  const version = page.locator('[data-programmversion]');
  await expect(version.locator('[data-version]')).toHaveText(/^Version \d+\.\d+\.\d+$/);
  await expect(version.locator('[data-neuigkeit]')).toHaveCount(1);
  await expect(version.locator('[data-neuigkeit] h3')).toContainText('Schritt 10');
  await version.getByRole('button', { name: 'Frühere Schritte zeigen' }).click();
  await expect(version.locator('[data-neuigkeit]')).toHaveCount(11);
  await expect(version.locator('[data-neuigkeit] h3').nth(1)).toContainText('Schritt 9');
  await expect(version.locator('[data-neuigkeit] h3').nth(2)).toContainText('Schritt 8');
  await expect(version.locator('[data-neuigkeit] h3').nth(3)).toContainText('Schritt 7');
  await version.getByRole('button', { name: 'Nur das Neueste zeigen' }).click();
  await expect(version.locator('[data-neuigkeit]')).toHaveCount(1);

  // Haken „mit jeder Sicherung“: Standard aus, lässt sich schalten.
  const haken = karte.getByLabel('Ansichtsfassung mit jeder Sicherung');
  await expect(haken).not.toBeChecked();
  await haken.click();
  await expect(haken).toBeChecked();
  await haken.click();
  await expect(haken).not.toBeChecked();
});

test('Ansichtsfassung speichern fragt die Passphrase mittig ab', async ({ page }) => {
  await oeffneSicherung(page);
  await page.getByRole('button', { name: 'Ansichtsfassung speichern …' }).click();
  const dialog = page.getByRole('dialog', { name: 'Ansichtsfassung speichern' });
  await expect(dialog).toBeVisible();
  const feld = dialog.getByLabel('Passphrase des Haushalts');
  await expect(feld).toBeFocused();
  await expect(feld).toHaveAttribute('type', 'password');

  // Leer und falsch: verständlicher Satz, Dialog bleibt offen.
  await dialog.getByRole('button', { name: 'Speichern …' }).click();
  await expect(dialog.getByRole('alert')).toHaveText('Bitte die Passphrase eingeben.');
  await feld.fill('falsch-falsch');
  await dialog.getByRole('button', { name: 'Speichern …' }).click();
  await expect(dialog.getByRole('alert')).toHaveText(
    'Die Passphrase stimmt nicht. Es ist dieselbe wie zum Öffnen des Haushalts.',
  );

  // Esc bricht ab.
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);

  // Richtig: gespeichert (in der Vorschau nur nachgespielt), Meldung in der Karte.
  await page.getByRole('button', { name: 'Ansichtsfassung speichern …' }).click();
  await dialog.getByLabel('Passphrase des Haushalts').fill(BEISPIEL_PASSPHRASE);
  await dialog.getByRole('button', { name: 'Speichern …' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator('[data-notfall-meldung="gut"]')).toContainText('Ansichtsfassung');
});

test('nur ansehen: Haken gesperrt, speichern geht trotzdem', async ({ page }) => {
  await page.goto('/?zustand=offen&seite=sicherung&nurlesen=1');
  await page.locator('[data-notfall]').waitFor();
  await aufklappen(page, 'data-notfall');
  await expect(page.getByLabel('Ansichtsfassung mit jeder Sicherung')).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Ansichtsfassung speichern …' })).toBeEnabled();
});

test('die Ansichtsfassung öffnet sich ohne Netz und entschlüsselt mit der Passphrase', async ({ page }, info) => {
  const anfragen = await oeffneAnsichtsfassung(page, info);
  await expect(page.getByText('Stand: 30.11.2026, nur Ansicht')).toBeVisible();
  // Vor dem Entschlüsseln steht nichts aus dem Haushalt auf der Seite.
  await expect(page.locator('body')).not.toContainText('Gemeinschaftskonto');

  // Falsche Passphrase: verständlicher Satz.
  await entsperren(page, 'nicht-die-richtige');
  await expect(page.getByRole('alert')).toHaveText(
    'Die Passphrase stimmt nicht. Es ist dieselbe wie zum Öffnen des Haushaltsbuchs – bitte noch einmal eingeben.',
    { timeout: 15_000 },
  );
  await expect(page.locator('body')).toHaveAttribute('data-ansicht', 'gesperrt');

  // Richtige Passphrase: Start mit Kennzahlen, dann die anderen Bereiche über Reiter.
  await entsperren(page, BEISPIEL_PASSPHRASE);
  await expect(page.locator('body')).toHaveAttribute('data-ansicht', 'offen', { timeout: 15_000 });
  await expect(page.getByRole('heading', { level: 1 })).toContainText('Haushaltsbuch – ');
  await expect(page.locator('.wert__zahl').first()).toHaveText('8.111,20 €');
  const bereiche = page.getByRole('navigation', { name: 'Bereiche' });
  await expect(bereiche.getByRole('button')).toHaveText([
    'Start',
    'Konten',
    'Buchungen',
    'Verträge',
    'Rücklagen',
    'Steuern',
  ]);
  await bereiche.getByRole('button', { name: 'Konten' }).click();
  const konten = page.getByRole('region', { name: 'Konten' });
  await expect(konten).toBeVisible();
  await expect(konten.getByRole('row', { name: /Gemeinschaftskonto/ })).toContainText('2.184,37 €');
  await bereiche.getByRole('button', { name: 'Verträge' }).click();
  await expect(page.getByRole('region', { name: 'Verträge' }).locator('article').first()).toBeVisible();

  // Keine Textlinks, nichts aus dem Netz.
  expect(await page.locator('a').count()).toBe(0);
  expect(anfragen).toEqual([]);

  // Schließen vergisst den Inhalt.
  await page.getByRole('button', { name: 'Schließen' }).click();
  await expect(page.locator('body')).toHaveAttribute('data-ansicht', 'gesperrt');
  await expect(page.locator('body')).not.toContainText('Gemeinschaftskonto');
});

test('die Ansichtsfassung läuft im schmalen Fenster nicht seitlich über', async ({ page }, info) => {
  await page.setViewportSize({ width: 420, height: 800 });
  await oeffneAnsichtsfassung(page, info);
  await ohneUeberlauf(page, 'gesperrt');
  await entsperren(page, BEISPIEL_PASSPHRASE);
  await expect(page.locator('body')).toHaveAttribute('data-ansicht', 'offen', { timeout: 15_000 });
  for (const bereich of ['Start', 'Konten', 'Buchungen', 'Verträge', 'Rücklagen', 'Steuern']) {
    await page.getByRole('navigation', { name: 'Bereiche' }).getByRole('button', { name: bereich }).click();
    await ohneUeberlauf(page, bereich);
  }
});

test.describe('Bildvergleich Notfallfassung', () => {
  test('sicherung-mit-ansichtsfassung', async ({ page }) => {
    await oeffneSicherung(page);
    await aufklappen(page, 'data-notfall');
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('notfall-sicherung.png', { fullPage: true });
  });

  test('passphrase-dialog', async ({ page }) => {
    await oeffneSicherung(page);
    await page.getByRole('button', { name: 'Ansichtsfassung speichern …' }).click();
    await page.getByRole('dialog', { name: 'Ansichtsfassung speichern' }).waitFor();
    await expect(page).toHaveScreenshot('notfall-passphrase.png');
  });

  test('ansichtsfassung-gesperrt', async ({ page }, info) => {
    await oeffneAnsichtsfassung(page, info);
    await expect(page).toHaveScreenshot('notfall-ansicht-gesperrt.png');
  });

  test('ansichtsfassung-geoeffnet', async ({ page }, info) => {
    await oeffneAnsichtsfassung(page, info);
    await entsperren(page, BEISPIEL_PASSPHRASE);
    await expect(page.locator('body')).toHaveAttribute('data-ansicht', 'offen', { timeout: 15_000 });
    // Lange Tabelle mit Fließtext: Die Kantenglättung der eingebetteten Schrift weicht zwischen Rechnern etwas
    // mehr ab als bei den Seiten des Programms (gemessen 1 %). Inhalt prüfen die Tests oben.
    await expect(page).toHaveScreenshot('notfall-ansicht-start.png', { fullPage: true, maxDiffPixelRatio: 0.02 });
    await page.getByRole('navigation', { name: 'Bereiche' }).getByRole('button', { name: 'Verträge' }).click();
    await expect(page).toHaveScreenshot('notfall-ansicht-vertraege.png', { fullPage: true, maxDiffPixelRatio: 0.02 });
  });

  test('ansichtsfassung-dunkel', async ({ page }, info) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await oeffneAnsichtsfassung(page, info);
    await entsperren(page, BEISPIEL_PASSPHRASE);
    await expect(page.locator('body')).toHaveAttribute('data-ansicht', 'offen', { timeout: 15_000 });
    await page.getByRole('navigation', { name: 'Bereiche' }).getByRole('button', { name: 'Konten' }).click();
    await expect(page).toHaveScreenshot('notfall-ansicht-dunkel.png');
  });
});
