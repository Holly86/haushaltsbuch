import { expect, test, type Locator, type Page } from '@playwright/test';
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
  // Schritt 7 · V: Der Name kommt aus der Kategorie („Wohnen › Miete“).
  await expect(dialog.locator('[data-vertrag-feld="name"]')).toHaveValue('Miete');
  await expect(dialog.locator('[data-vertrag-feld="anbieter"]')).toHaveValue('Hausverwaltung Beispiel');
  await expect(dialog.locator('[data-vertrag-feld="rate"]')).toHaveValue('1.240,00');
  await expect(dialog.locator('[data-vertrag-feld="erste_faelligkeit"]')).toHaveValue('01.10.2026');
  await expect(dialog.getByLabel('Wie oft')).toHaveValue('monatlich');
  await expect(dialog.getByLabel('Belastungskonto')).toHaveValue(/\d+/);
  await expect(dialog.getByLabel('Belastungskonto').locator('option:checked')).toHaveText('Gemeinschaftskonto');
  // Weniger Wichtiges steht in zugeklappten Abschnitten.
  await dialog.locator('[data-vertrag-abschnitt="monatsplan"] .abschnitt__knopf').click();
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
  // Ergänzen: Kündigungsfrist (Abschnitt „Laufzeit und Kündigung“).
  await dialog.locator('[data-vertrag-abschnitt="laufzeit"] .abschnitt__knopf').click();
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
  await expect(abschnitt.locator('.abschnitt__status .pille')).toHaveText('3');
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
  // Schritt 7 · V: Name aus der Kategorie, Anbieter daneben; die Umbuchung als „von → an“.
  await expect(karte.locator('[data-vorschlag]').first()).toContainText('Miete');
  await expect(karte.locator('[data-vorschlag]').first()).toContainText('Hausverwaltung Beispiel');
  await expect(karte.locator('[data-vorschlag-gruppe="umbuchungen"]')).toContainText('Girokonto Lena → Tagesgeld');
  await expect(page.getByText('Noch keine Verträge', { exact: false })).toHaveCount(0);
  await karte.locator('[data-vorschlag]').first().getByRole('button', { name: 'Vertrag anlegen …' }).click();
  await expect(page.locator('[data-vorschlag-dialog="vertrag"]')).toBeVisible();
});

/** Öffnet die Miete vom 01.11. – der November hat seit Schritt 9 mehr als eine Seite (55 Buchungen). */
async function mieteOeffnen(page: Page) {
  await page.locator('[data-buchung-zeile]').first().waitFor();
  await page.getByRole('button', { name: 'Weiter →' }).click();
  await expect(page.getByText('Seite 2 von 2')).toBeVisible();
  await page.locator('[data-buchung-zeile]').filter({ hasText: 'Hausverwaltung Beispiel' }).first().click();
}

test('Nach dem Zuordnen einer Kategorie: Folgefrage als Meldung mit „Vertrag anlegen …“', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=geld&reiter=buchungen');
  await mieteOeffnen(page);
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
  await mieteOeffnen(page);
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
  await expect(dialog.getByLabel('Händler')).toHaveValue('Elektro Beispiel GmbH');
  await expect(dialog.getByLabel('Kaufdatum')).toHaveValue('24.11.2026');
  await expect(dialog.getByLabel('Preis in €')).toHaveValue('649,00');
  await dialog.getByRole('textbox', { name: 'Gegenstand' }).fill('Waschmaschine');
  await dialog.getByLabel('Herstellergarantie').fill('24');
  await expect(dialog.locator('.knopf--haupt')).toHaveText('Aufnehmen');
  await dialog.getByRole('button', { name: 'Aufnehmen' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator('.meldung')).toContainText('Vorschau: Hier würde jetzt angelegt.');
});

// ── Schritt 7 · V · Vertragsvorschläge (Szenario mit vielen Vorschlägen und lokaler KI) ──────────

async function vieleVorschlaege(page: Page, breite = 1440, mehr = '') {
  await page.setViewportSize({ width: breite, height: 900 });
  await oeffne(page, `zustand=offen&seite=vertraege&szenario=vorschlaege&tempo=schnell${mehr}`);
  const abschnitt = page.locator('[data-vertrag-vorschlaege]');
  const knopf = abschnitt.locator('.abschnitt__knopf');
  await knopf.waitFor();
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
  await abschnitt.locator('[data-vorschlag]').first().waitFor();
  return abschnitt;
}

function eintrag(abschnitt: Locator, text: string) {
  return abschnitt.locator('[data-vorschlag]').filter({ hasText: text });
}

test.describe('Bildvergleich Vertragsvorschläge', () => {
  test('vorschlaege-liste', async ({ page }) => {
    const abschnitt = await vieleVorschlaege(page);
    await abschnitt.evaluate((e) => e.scrollIntoView());
    await page.mouse.move(5, 5);
    await expect(page).toHaveScreenshot('vorschlaege-liste.png', { maxDiffPixelRatio: 0.02 });
  });

  test('vorschlaege-liste-dunkel-schmal', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    const abschnitt = await vieleVorschlaege(page, 900);
    await abschnitt.evaluate((e) => e.scrollIntoView());
    await eintrag(abschnitt, 'Autobank').getByRole('button', { name: /^Weitere Möglichkeiten/ }).click();
    await expect(page).toHaveScreenshot('vorschlaege-liste-dunkel-schmal.png', { maxDiffPixelRatio: 0.02 });
    const masse = await page.evaluate(() => ({
      inhalt: document.documentElement.scrollWidth,
      fenster: document.documentElement.clientWidth,
    }));
    expect(masse.inhalt).toBeLessThanOrEqual(masse.fenster);
  });

  test('vorschlag-vertrag-dialog-aenderung', async ({ page }) => {
    const abschnitt = await vieleVorschlaege(page);
    await eintrag(abschnitt, 'Hausverwaltung Beispiel').getByRole('button', { name: 'Vertrag anlegen …' }).click();
    await page.locator('[data-vorschlag-uebersicht]').waitFor();
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('vorschlag-vertrag-dialog-aenderung.png');
  });
});

test('Liste: gruppiert und nach Bedeutung sortiert, ein Hauptweg je Eintrag, Rest im Menü', async ({ page }) => {
  const abschnitt = await vieleVorschlaege(page);
  const gruppen = await abschnitt.locator('[data-vorschlag-gruppe]').evaluateAll((liste) =>
    liste.map((g) => g.getAttribute('data-vorschlag-gruppe')),
  );
  expect(gruppen).toEqual(['wohnen', 'versicherungen', 'kredite', 'abos', 'sonstiges', 'umbuchungen']);
  // Wohnen: Miete (1.240 € im Monat) vor Strom (96 €).
  const wohnen = abschnitt.locator('[data-vorschlag-gruppe="wohnen"] [data-vorschlag]');
  await expect(wohnen.first()).toContainText('Miete');
  await expect(wohnen.nth(1)).toContainText('Strom');
  // Große Angaben und die Betragsänderung als Text aus dem Kern.
  const miete = wohnen.first();
  // ohne Vorzeichen, wie die Rate in der Vertragsliste.
  await expect(miete.locator('.vs-zeile__betrag .zahl')).toHaveText('1.240,00 €');
  await expect(miete).toContainText('monatlich');
  await expect(miete).toContainText('nächste 01.12.2026');
  await expect(miete).toContainText('Vertrag: sehr wahrscheinlich');
  await expect(miete.locator('[data-vorschlag-aenderung]')).toHaveText(
    '▴ Zuletzt 1.240,00 €, vorher 1.120,00 € – Erhöhung ab 10/2026?',
  );
  // Ein Hauptweg als Knopf, keine drei gleichrangigen. Die Miete hat schon einen
  // Planposten – neben dem Hauptweg nur noch „Nein, kein Vertrag“, als kleiner Knopf statt Menü.
  await expect(miete.getByRole('button', { name: 'Vertrag anlegen …' })).toBeVisible();
  await expect(miete.getByRole('button', { name: /^Weitere Möglichkeiten/ })).toHaveCount(0);
  await expect(miete.locator('[data-vorschlag-neben]')).toHaveText('Nein, kein Vertrag');
  await expect(miete.locator('[data-vorschlag-neben]')).not.toHaveClass(/knopf--haupt/);
  // Das Menü „…“ mit der Tastatur: öffnen, Pfeil, Esc (Kredit ohne Planposten: zwei Punkte).
  const kredit = eintrag(abschnitt, 'Autobank');
  const menue = kredit.getByRole('button', { name: /^Weitere Möglichkeiten/ });
  await menue.focus();
  await page.keyboard.press('Enter');
  const punkte = kredit.getByRole('menuitem');
  await expect(punkte).toHaveText(['Nur als Planposten …', 'Nein, kein Vertrag']);
  await expect(punkte.first()).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(punkte.nth(1)).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(punkte).toHaveCount(0);
  await expect(menue).toBeFocused();
  // Strom hat schon einen Planposten: kein Menü, nur der Knopf „Nein, kein Vertrag“ – er nimmt den Eintrag weg.
  const strom = eintrag(abschnitt, 'Stadtwerke');
  await expect(strom.getByRole('button', { name: /^Weitere Möglichkeiten/ })).toHaveCount(0);
  await strom.getByRole('button', { name: 'Strom: Nein, kein Vertrag' }).click();
  await expect(eintrag(abschnitt, 'Stadtwerke')).toHaveCount(0);
  await expect(page.locator('.meldung').last()).toContainText('Erledigt: Strom');
  // Doppelte: der Verein auf zwei Konten steht einmal da.
  await expect(eintrag(abschnitt, 'Kanuclub')).toHaveCount(1);
  await expect(eintrag(abschnitt, 'Kanuclub')).toContainText('Gleiche Gegenpartei auch von Girokonto Tom');
  // Zahlungsdienst mit festem Betrag bleibt – mit Hinweis.
  await expect(eintrag(abschnitt, 'Musikdienst Beispiel Abo').or(eintrag(abschnitt, 'PayPal'))).toContainText('Bezahlt über PayPal');
});

test('Ausgeblendet: offensichtlich keine Verträge mit Grund und „Doch anzeigen“', async ({ page }) => {
  const abschnitt = await vieleVorschlaege(page);
  const aus = abschnitt.locator('[data-vorschlag-ausgeblendet]');
  await expect(aus.locator('.abschnitt__knopf')).toContainText('3 ausgeblendet – wohl keine Verträge');
  await aus.locator('.abschnitt__knopf').click();
  await expect(aus).toContainText('Baumarkt – Einkäufe, kein Vertrag.');
  await expect(aus).toContainText('Abrechnung einer Kreditkarte – ein Ausgleich zwischen eigenen Konten, kein Vertrag.');
  await expect(aus).toContainText('Zahlungsdienst PayPal mit wechselnden Beträgen');
  // Nichts davon als Eintrag mit „Vertrag anlegen …“.
  await expect(eintrag(abschnitt, 'Kartenbank')).toHaveCount(0);
  await aus.locator('.vs-aus__zeile').filter({ hasText: 'Kartenbank' }).getByRole('button', { name: 'Doch anzeigen' }).click();
  await expect(page.locator('.meldung').last()).toContainText('„Kartenbank Beispiel“ jetzt wieder in der Liste');
});

test('Mehrfachauswahl: Ausgewählte anlegen, Meldung mit Rückgängig', async ({ page }) => {
  const abschnitt = await vieleVorschlaege(page);
  const sammel = abschnitt.locator('[data-vorschlag-sammel]');
  await expect(sammel).toBeDisabled();
  await eintrag(abschnitt, 'Hausverwaltung').getByRole('checkbox').check();
  await eintrag(abschnitt, 'Autobank').getByRole('checkbox').check();
  await expect(sammel).toHaveText('Ausgewählte anlegen (2)');
  // Zweite Stufe – der rote Hauptknopf der Seite bleibt „Vertrag anlegen“.
  await expect(sammel).not.toHaveClass(/knopf--haupt/);
  await expect(page.locator('main .knopf--haupt')).toHaveCount(1);
  await sammel.click();
  const meldung = page.locator('.meldung').last();
  await expect(meldung).toContainText('gewählten Vorschläge jetzt einzeln angelegt');
  await expect(eintrag(abschnitt, 'Hausverwaltung')).toHaveCount(0);
  await expect(eintrag(abschnitt, 'Autobank')).toHaveCount(0);
  await meldung.getByRole('button', { name: 'Rückgängig' }).click();
  await expect(eintrag(abschnitt, 'Hausverwaltung')).toHaveCount(1);
  await expect(eintrag(abschnitt, 'Autobank')).toHaveCount(1);
  // „Alle wählen“ wählt alle, die sich ohne Dialog anlegen lassen.
  await abschnitt.getByLabel('Alle wählen').check();
  await expect(sammel).toHaveText(/^Ausgewählte anlegen \(\d+\)$/);
});

test('Mit KI einordnen: Fortschritt unten rechts, danach Namen der KI und „kein Vertrag“ ausgeblendet', async ({ page }) => {
  const abschnitt = await vieleVorschlaege(page, 1440, '');
  await expect(abschnitt.locator('[data-vorschlag-ki-stand]')).toContainText('Nach festen Regeln eingeordnet.');
  await abschnitt.locator('[data-vorschlag-ki-knopf]').click();
  await expect(page.locator('[data-ki-status]')).toBeVisible();
  await expect(page.locator('[data-ki-status]')).toContainText('Vorschläge einordnen');
  await expect(abschnitt.locator('[data-vorschlag-ki-stand]')).toContainText('Alle Vertragsvorschläge sind von der KI eingeordnet.', {
    timeout: 15_000,
  });
  await expect(page.locator('.meldung').last()).toContainText('Die KI hat 8 Vorschläge eingeordnet.');
  await expect(eintrag(abschnitt, 'Hausverwaltung Beispiel')).toContainText('Mietvertrag');
  await expect(eintrag(abschnitt, 'Hausverwaltung Beispiel')).toContainText('von der KI eingeordnet');
  await expect(eintrag(abschnitt, 'Hausverwaltung Beispiel')).toContainText('Hinweis der KI (allgemein, bitte im Vertrag prüfen)');
  await expect(eintrag(abschnitt, 'Spendenwerk')).toHaveCount(0);
  const aus = abschnitt.locator('[data-vorschlag-ausgeblendet]');
  await aus.locator('.abschnitt__knopf').click();
  await expect(aus).toContainText('Laut KI kein Vertrag: eine regelmäßige Spende, kein Vertrag');
  // Ohne Knopf, wenn alles eingeordnet ist.
  await expect(abschnitt.locator('[data-vorschlag-ki-knopf]')).toHaveCount(0);
});

test('Dialog aus der Liste: Übersicht oben, wenige Felder, Rest zugeklappt, „Mit KI ergänzen“', async ({ page }) => {
  const abschnitt = await vieleVorschlaege(page);
  await eintrag(abschnitt, 'Hausverwaltung Beispiel').getByRole('button', { name: 'Vertrag anlegen …' }).click();
  const dialog = page.locator('[data-vorschlag-dialog="vertrag"]');
  const uebersicht = dialog.locator('[data-vorschlag-uebersicht]');
  await expect(uebersicht.locator('[data-vorschlag-betrag]')).toHaveText('1.240,00 €');
  await expect(uebersicht).toContainText('Gemeinschaftskonto');
  await expect(uebersicht).toContainText('01.12.2026');
  await expect(uebersicht.locator('[data-vorschlag-sicherheit]')).toHaveText('Vertrag: sehr wahrscheinlich');
  await expect(uebersicht.locator('[data-vorschlag-aenderung]')).toContainText('Erhöhung ab 10/2026?');
  await expect(dialog.locator('[data-vorschlag-kopf]')).toContainText('Beim Speichern gilt der frühere Betrag bis zur Änderung');
  // der frühere Betrag direkt beim Feld, mit ihm verbunden.
  const vorher = dialog.locator('[data-vertrag-vorher]');
  await expect(vorher).toHaveText('Bis 30.09.2026: 1.120,00 € (wird mitgespeichert) – dieser Betrag ab 01.10.2026.');
  await expect(dialog.locator('[data-vertrag-feld="rate"]')).toHaveAttribute('aria-describedby', (await vorher.getAttribute('id')) ?? '');
  // Die Gruppe des Vorschlags steht im Formular und wird mitgespeichert.
  await expect(dialog.locator('[data-vertrag-feld="gruppe"] option:checked')).toHaveText('Wohnen und Energie');
  // Rhythmus-Texte aus dem Kern.
  await expect(dialog.getByLabel('Wie oft').locator('option')).toHaveText([
    'jeden Monat',
    'alle 3 Monate',
    'alle 6 Monate',
    'einmal im Jahr',
    'nur einmal',
  ]);
  // Oben nur das Nötige; Laufzeit, Erkennen, Monatsplan, Unterlagen und Buchungen zugeklappt.
  for (const kennung of ['laufzeit', 'erkennen', 'monatsplan', 'unterlagen']) {
    await expect(dialog.locator(`[data-vertrag-abschnitt="${kennung}"] .abschnitt__knopf`)).toHaveAttribute('aria-expanded', 'false');
  }
  await expect(dialog.locator('[data-vorschlag-buchungen] .abschnitt__knopf')).toHaveAttribute('aria-expanded', 'false');
  await expect(dialog.locator('[data-vertrag-feld="kuendigungsfrist_zahl"]')).toHaveCount(0);
  await expect(dialog.locator('.knopf--haupt')).toHaveCount(1);
  // Mit Tastatur aufklappen.
  await dialog.locator('[data-vertrag-abschnitt="laufzeit"] .abschnitt__knopf').focus();
  await page.keyboard.press('Enter');
  await expect(dialog.locator('[data-vertrag-feld="kuendigungsfrist_zahl"]')).toBeVisible();
  // „Mit KI ergänzen“: Der Name wird übernommen; was der Mensch geändert hat, bleibt.
  await dialog.locator('[data-vertrag-feld="anbieter"]').fill('Hausverwaltung Beispiel GmbH');
  await dialog.getByRole('button', { name: 'Mit KI ergänzen' }).click();
  await expect(dialog.locator('[data-vorschlag-ki-hinweis]')).toBeVisible({ timeout: 15_000 });
  await expect(dialog.locator('[data-vertrag-feld="name"]')).toHaveValue('Mietvertrag');
  await expect(dialog.locator('[data-vertrag-feld="anbieter"]')).toHaveValue('Hausverwaltung Beispiel GmbH');
  await expect(dialog.locator('[data-vorschlag-ki]')).toContainText('Von der KI ergänzt');
  // Speichern schließt den Dialog und meldet.
  await dialog.getByRole('button', { name: 'Speichern' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator('.meldung').first()).toContainText('Vorschau');
});

test('Umbuchungs-Formular – Übersicht oben, Rhythmus aus dem Kern, Buchungen zugeklappt am Ende', async ({ page }) => {
  await startMitAllen(page);
  const zeile = page.locator('[data-aufgabe]').filter({ hasText: 'Girokonto Lena → Tagesgeld' });
  const knopf = zeile.locator('.aufgabe__zeile');
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
  await zeile.getByRole('button', { name: 'Als regelmäßige Umbuchung planen …' }).click();
  const dialog = page.locator('[data-vorschlag-dialog="umbuchung"]');
  await dialog.locator('[data-umbuchung-formular]').waitFor();
  await expect(dialog.locator('[data-vorschlag-uebersicht] [data-vorschlag-betrag]')).toHaveText('50,00 €');
  await expect(dialog.locator('[data-umbuchung-feld="rhythmus"] option')).toHaveText([
    'jeden Monat',
    'alle 3 Monate',
    'alle 6 Monate',
    'einmal im Jahr',
  ]);
  await expect(dialog).toContainText('überweisen Sie selbst');
  const buchungen = dialog.locator('[data-vorschlag-buchungen]');
  await expect(buchungen.locator('.abschnitt__knopf')).toHaveAttribute('aria-expanded', 'false');
  await expect(buchungen).toContainText('Zugehörige Buchungen: 4 (2 Umbuchungen, je zwei Seiten)');
  // Am Ende des Formulars: nach dem letzten Feld.
  const reihenfolge = await dialog.locator('[data-umbuchung-formular]').evaluate((form) => {
    const feld = form.querySelector('[data-umbuchung-feld="naechster"]');
    const liste = form.querySelector('[data-vorschlag-buchungen]');
    return feld && liste ? feld.compareDocumentPosition(liste) & Node.DOCUMENT_POSITION_FOLLOWING : 0;
  });
  expect(reihenfolge).toBeTruthy();
});
