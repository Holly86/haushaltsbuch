import { expect, test, type Page } from '@playwright/test';
import { oeffne, oeffneSeite } from './hilfen';

// R3 · Vorschläge aus Buchungen (docs/PLAN-SCHRITT-6.md). Daten: Beispielhaushalt aus dem Kern
// (vorschau-daten.json). Gespeichert wird in der Vorschau nichts; geprüft werden Ablauf, Vorbelegung
// und Rückmeldung.

async function startMitAllen(page: Page) {
  await oeffneSeite(page, 'start');
  await page.locator('[data-zu-erledigen]').waitFor();
  const alle = page.getByRole('button', { name: /^Alle \d+ zeigen$/ });
  if (await alle.isVisible()) await alle.click();
}

function vorschlag(page: Page, text: string) {
  return page.locator('[data-aufgabe]').filter({ hasText: text });
}

async function aufklappen(page: Page, text: string) {
  const zeile = vorschlag(page, text);
  const knopf = zeile.locator('.aufgabe__zeile');
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
  return zeile;
}

test.describe('Bildvergleich Vorschläge', () => {
  test('vorschlag-vertrag-dialog', async ({ page }) => {
    await startMitAllen(page);
    const zeile = await aufklappen(page, 'Hausverwaltung Beispiel');
    await zeile.getByRole('button', { name: 'Vertrag anlegen …' }).click();
    const dialog = page.locator('[data-vorschlag-dialog="vertrag"]');
    await dialog.locator('[data-vorschlag-kopf]').waitFor();
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('vorschlag-vertrag-dialog.png');
  });

  test('vorschlag-vertrag-dialog-dunkel-schmal', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.setViewportSize({ width: 900, height: 900 });
    await startMitAllen(page);
    const zeile = await aufklappen(page, 'Stadtwerke');
    await zeile.getByRole('button', { name: 'Vertrag anlegen …' }).click();
    const dialog = page.locator('[data-vorschlag-dialog="vertrag"]');
    await dialog.locator('[data-vorschlag-kopf]').waitFor();
    await dialog.getByRole('button', { name: /Zugehörige Buchungen/ }).click();
    await page.mouse.move(450, 5);
    await expect(page).toHaveScreenshot('vorschlag-vertrag-dialog-dunkel-schmal.png');
    const masse = await page.evaluate(() => ({
      inhalt: document.documentElement.scrollWidth,
      fenster: document.documentElement.clientWidth,
    }));
    expect(masse.inhalt).toBeLessThanOrEqual(masse.fenster);
  });
});

test('Zu erledigen: Vorschlag „Vertrag mit …?“ nennt Rhythmus, Betrag und nächste Zahlung', async ({ page }) => {
  await startMitAllen(page);
  const zeile = await aufklappen(page, 'Hausverwaltung Beispiel');
  await expect(zeile.locator('.aufgabe__etikett')).toHaveText('Vertrag?');
  await expect(zeile.locator('.aufgabe__titel')).toHaveText('Vertrag mit „Hausverwaltung Beispiel“?');
  await expect(zeile).toContainText('2 Zahlungen jeden Monat, zuletzt 1.240,00 € am 01.11.2026 von Gemeinschaftskonto.');
  await expect(zeile).toContainText('kommt die nächste am 01.12.2026');
  // Die Miete hat schon einen Planposten: kein „Nur als Planposten …“.
  await expect(zeile.getByRole('button', { name: 'Nur als Planposten …' })).toHaveCount(0);
  await expect(zeile.getByRole('button', { name: 'Nein, kein Vertrag' })).toBeVisible();
});

test('Vorschlag → vorausgefülltes Formular → anlegen → Meldung, Vorschlag ist weg', async ({ page }) => {
  await startMitAllen(page);
  const vorher = await page.locator('[data-aufgabe]').count();
  const zeile = await aufklappen(page, 'Hausverwaltung Beispiel');
  await zeile.getByRole('button', { name: 'Vertrag anlegen …' }).click();

  const dialog = page.locator('[data-vorschlag-dialog="vertrag"]');
  await expect(dialog.getByRole('heading', { level: 2 })).toHaveText('Neuer Vertrag');
  await expect(dialog).toContainText('Vorschlag aus Buchungen');
  await expect(dialog).toContainText('Vorausgefüllt aus 2 Buchungen');
  // Vorbelegt aus den Buchungen: Anbieter, Betrag, Rhythmus, erste Fälligkeit, Konto, Planposten.
  await expect(dialog.locator('[data-vertrag-feld="name"]')).toHaveValue('Hausverwaltung Beispiel');
  await expect(dialog.locator('[data-vertrag-feld="anbieter"]')).toHaveValue('Hausverwaltung Beispiel');
  await expect(dialog.locator('[data-vertrag-feld="rate"]')).toHaveValue('1.240,00');
  await expect(dialog.locator('[data-vertrag-feld="erste_faelligkeit"]')).toHaveValue('01.10.2026');
  await expect(dialog.getByLabel('Wie oft')).toHaveValue('monatlich');
  await expect(dialog.getByLabel('Belastungskonto')).toHaveValue(/\d+/);
  await expect(dialog.getByLabel('Belastungskonto').locator('option:checked')).toHaveText('Gemeinschaftskonto');
  await expect(dialog.getByLabel('Planposten').locator('option:checked')).toHaveText(/^Gehört zu: /);
  // Datumsfelder mit Kalender.
  await expect(dialog.getByRole('button', { name: /Kalender/ }).first()).toBeVisible();
  // Die zugehörigen Buchungen stehen zugeklappt darüber.
  const buchungen = dialog.locator('[data-vorschlag-buchungen]');
  await expect(buchungen).toContainText('Zugehörige Buchungen (2)');
  await buchungen.getByRole('button', { name: /Zugehörige Buchungen/ }).click();
  await expect(buchungen.locator('.vs-buchung')).toHaveCount(2);
  await expect(buchungen.locator('.vs-buchung').first()).toContainText('01.11.2026');
  await expect(buchungen.locator('.vs-buchung').first()).toContainText('−1.240,00 €');
  // Ergänzen: Kündigungsfrist.
  await dialog.locator('[data-vertrag-feld="kuendigungsfrist_zahl"]').fill('3');
  // Ein roter Hauptknopf: Speichern.
  await expect(dialog.locator('.knopf--haupt')).toHaveCount(1);
  await dialog.getByRole('button', { name: 'Speichern' }).click();

  await expect(dialog).toHaveCount(0);
  await expect(page.locator('.meldung')).toContainText('Vorschau: Hier würde jetzt angelegt.');
  await expect(vorschlag(page, 'Hausverwaltung Beispiel')).toHaveCount(0);
  await expect(page.locator('[data-aufgabe]')).toHaveCount(vorher - 1);
});

test('Vorschlag abbrechen lässt ihn stehen, „Nein, kein Vertrag“ nimmt ihn weg', async ({ page }) => {
  await startMitAllen(page);
  let zeile = await aufklappen(page, 'Stadtwerke');
  await zeile.getByRole('button', { name: 'Vertrag anlegen …' }).click();
  const dialog = page.locator('[data-vorschlag-dialog="vertrag"]');
  await dialog.locator('[data-vorschlag-kopf]').waitFor();
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  await expect(vorschlag(page, 'Stadtwerke')).toHaveCount(1);

  zeile = await aufklappen(page, 'Stadtwerke');
  await zeile.getByRole('button', { name: 'Nein, kein Vertrag' }).click();
  await expect(vorschlag(page, 'Stadtwerke')).toHaveCount(0);
});

test('Verträge: gefundene Vorschläge als Abschnitt, „Vertrag anlegen …“ öffnet das Formular', async ({ page }) => {
  await oeffneSeite(page, 'vertraege');
  const abschnitt = page.locator('[data-vertrag-vorschlaege]');
  await expect(abschnitt).toContainText('In den Buchungen gefunden');
  // Zwei Verträge und die regelmäßige Umbuchung (Lenas Sparrate, Schritt 7 · U).
  await expect(abschnitt.locator('.pille')).toHaveText('3');
  const knopf = abschnitt.locator('.abschnitt__knopf');
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
  const eintrag = abschnitt.locator('[data-vorschlag]').filter({ hasText: 'Stadtwerke' });
  await eintrag.getByRole('button', { name: 'Vertrag anlegen …' }).click();
  const dialog = page.locator('[data-vorschlag-dialog="vertrag"]');
  await expect(dialog.locator('[data-vertrag-feld="rate"]')).toHaveValue('96,00');
  await expect(dialog.locator('[data-vertrag-feld="erste_faelligkeit"]')).toHaveValue('21.10.2026');
});

test('Leere Seite „Alle Verträge“ zeigt die gefundenen Vorschläge', async ({ page }) => {
  // Haushalt ohne Verträge: dieselben Beispieldaten, nur die Vertragsliste leer.
  await page.route('**/vorschau-daten.json', async (route) => {
    const antwort = await route.fetch();
    const daten = await antwort.json();
    for (const gruppe of daten.vertraege.ansicht.gruppen) gruppe.zeilen = [];
    await route.fulfill({ response: antwort, json: daten });
  });
  await oeffne(page, 'zustand=offen&seite=vertraege');
  const karte = page.locator('section.karte[data-vertrag-vorschlaege]');
  await expect(karte.getByRole('heading', { name: 'In den Buchungen gefunden' })).toBeVisible();
  await expect(karte.locator('[data-vorschlag]')).toHaveCount(3);
  await expect(karte).toContainText('Vertrag mit „Hausverwaltung Beispiel“?');
  await expect(karte).toContainText('Regelmäßige Umbuchung Girokonto Lena → Tagesgeld – planen?');
  await expect(page.getByText('Noch keine Verträge', { exact: false })).toHaveCount(0);
  await karte.locator('[data-vorschlag]').first().getByRole('button', { name: 'Vertrag anlegen …' }).click();
  await expect(page.locator('[data-vorschlag-dialog="vertrag"]')).toBeVisible();
});

test('Nach dem Zuordnen einer Kategorie: Folgefrage als Meldung mit „Vertrag anlegen …“', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=geld&reiter=buchungen');
  await page.locator('[data-buchung-zeile]').first().waitFor();
  await page.locator('[data-buchung-zeile]').filter({ hasText: 'Hausverwaltung Beispiel' }).first().click();
  const panel = page.locator('[data-seitenpanel]');
  await panel.getByRole('button', { name: 'Kategorie ändern' }).click();
  await panel.getByRole('button', { name: 'Speichern' }).click();
  const meldung = page.locator('.meldung--hinweis');
  await expect(meldung).toContainText('Steckt ein Vertrag hinter „Hausverwaltung Beispiel“?');
  // Der Buchungsdialog schließt nach dem Speichern (falls er noch offen ist: Esc).
  if (await panel.count()) await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);
  await meldung.getByRole('button', { name: 'Vertrag anlegen …' }).click();
  const dialog = page.locator('[data-vorschlag-dialog="vertrag"]');
  await expect(dialog.locator('[data-vertrag-feld="anbieter"]')).toHaveValue('Hausverwaltung Beispiel');
  // Erst Esc drücken, wenn das Fenster wirklich offen ist (unter Last kommt das einen Takt später).
  await expect(dialog).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
});

test('Nach dem Zuordnen: „Rückgängig“ in der Meldung, „Nein, kein Vertrag“ in der Folgefrage', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=geld&reiter=buchungen');
  await page.locator('[data-buchung-zeile]').filter({ hasText: 'Hausverwaltung Beispiel' }).first().click();
  const panel = page.locator('[data-seitenpanel]');
  await panel.getByRole('button', { name: 'Kategorie ändern' }).click();
  await panel.getByRole('button', { name: 'Speichern' }).click();
  await expect(page.locator('.meldung--gut').getByRole('button', { name: 'Rückgängig' })).toBeVisible();
  const frage = page.locator('.meldung--hinweis');
  await expect(frage.getByRole('button', { name: 'Vertrag anlegen …' })).toBeVisible();
  await frage.getByRole('button', { name: 'Nein, kein Vertrag' }).click();
  await expect(page.locator('.meldung--gut').last()).toContainText('kommt die Frage nicht wieder');
  await page.locator('.meldung--gut').first().getByRole('button', { name: 'Rückgängig' }).click();
  await expect(page.locator('.meldung').last()).toContainText('Vorschau');
});

/** Öffnet einen Beispiel-Vorschlag der Vorschau (Kauf, Nebenjob) wie ein Klick in „Zu erledigen“. */
async function beispielOeffnen(page: Page, art: 'besitz' | 'planposten') {
  await oeffneSeite(page, 'start');
  const ids = await page.evaluate(async () => (await (await fetch('/vorschau-daten.json')).json()).vorschlaege_beispiele);
  await page.evaluate(
    ({ aufgabeId, art }) =>
      window.dispatchEvent(new CustomEvent('hhb-vorschlag-oeffnen', { detail: { aufgabeId, art } })),
    { aufgabeId: ids[art] as number, art },
  );
  const dialog = page.locator(`[data-vorschlag-dialog="${art}"]`);
  await dialog.locator('[data-vorschlag-kopf]').waitFor();
  return dialog;
}

test('Planposten aus regelmäßigem Eingang: vorausgefüllt, speichern, Meldung', async ({ page }) => {
  const dialog = await beispielOeffnen(page, 'planposten');
  await expect(dialog.getByRole('heading', { level: 2 })).toHaveText('Neuer Planposten');
  await expect(dialog.getByLabel('Name')).toHaveValue('Bücherei am Markt');
  await expect(dialog.getByLabel('Art')).toHaveValue('einnahme');
  await expect(dialog.getByLabel('Betrag in €')).toHaveValue('450,00');
  await expect(dialog.getByLabel('Wie oft')).toHaveValue('monatlich');
  await expect(dialog.getByLabel('Gilt ab (Datum)')).toHaveValue('15.10.2026');
  await expect(dialog.getByLabel('Fällig am Tag des Monats')).toHaveValue('16');
  await expect(dialog.getByLabel(/^Erkennen an/)).toHaveValue('Bücherei am Markt');
  await expect(dialog.locator('.knopf--haupt')).toHaveCount(1);
  await dialog.getByRole('button', { name: 'Speichern' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator('.meldung')).toContainText('Vorschau: Hier würde jetzt angelegt.');
});

test('Kauf in Besitz aufnehmen: Händler, Datum und Preis vorbelegt, Gegenstand ergänzen', async ({ page }) => {
  const dialog = await beispielOeffnen(page, 'besitz');
  await expect(dialog.getByRole('heading', { level: 2 })).toHaveText('In Besitz aufnehmen');
  await expect(dialog).toContainText('Bitte den Gegenstand benennen');
  await expect(dialog.getByLabel('Händler')).toHaveValue('Elektro Brandt GmbH');
  await expect(dialog.getByLabel('Kaufdatum')).toHaveValue('24.11.2026');
  await expect(dialog.getByLabel('Preis in €')).toHaveValue('649,00');
  await dialog.getByRole('textbox', { name: 'Gegenstand' }).fill('Waschmaschine');
  await dialog.getByLabel('Herstellergarantie').fill('24');
  await expect(dialog.locator('.knopf--haupt')).toHaveText('Aufnehmen');
  await dialog.getByRole('button', { name: 'Aufnehmen' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator('.meldung')).toContainText('Vorschau: Hier würde jetzt angelegt.');
});
