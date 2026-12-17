import { expect, test, type Page } from '@playwright/test';
import { oeffne } from './hilfen';

// Schritt 10 · B2b · Befehlsleiste in „Suchen oder fragen“ (Strg K, „/“). Daten: Beispielhaushalt aus
// dem Kern (vorschau-daten.json › befehlsleiste) – Liste, Erkennen an Stichworten, Antworten „mit KI“
// (unordentliche Antworten eines lokalen Modells, vom Kern gelesen und geprüft), Vorschauen und
// Meldungen. ?ki=1 spielt „KI an“, &tempo=schnell kürzt das Warten.

const FELD = { name: 'Suchbegriff' } as const;

async function start(page: Page, adresse = ''): Promise<void> {
  await oeffne(page, `zustand=offen&seite=start${adresse}`);
  await page.locator('[data-kennzahl]').first().waitFor();
}

async function leiste(page: Page, adresse = ''): Promise<void> {
  await start(page, adresse);
  await page.keyboard.press('Control+k');
  await expect(page.getByRole('combobox', FELD)).toBeFocused();
  await page.locator('[data-befehl-vorlage]').first().waitFor();
}

test('Strg K und „/“ öffnen die Leiste, Esc schließt; der Fokus bleibt im Fenster und kehrt zurück', async ({ page }) => {
  await start(page);
  const dialog = page.getByRole('dialog', { name: 'Suchen oder fragen' });
  const knopf = page.getByRole('button', { name: 'Suchen oder fragen · Strg K' });
  // Das Kürzel steht im Knopf.
  await expect(knopf.locator('kbd')).toHaveText('Strg K');

  // „/“ von der Seite aus.
  await page.keyboard.press('/');
  await expect(dialog).toBeVisible();
  const feld = page.getByRole('combobox', FELD);
  await expect(feld).toBeFocused();
  await expect(feld).toHaveValue('');
  // Im Sichtfeld – auch auf einer langen Seite, die nach unten gerollt ist.
  const kasten = await dialog.boundingBox();
  expect(kasten!.y).toBeGreaterThanOrEqual(0);
  expect(kasten!.y + kasten!.height).toBeLessThanOrEqual(900);
  // Im Feld ist „/“ ein Zeichen wie jedes andere.
  await page.keyboard.type('a/b');
  await expect(feld).toHaveValue('a/b');
  await feld.fill('');

  // Fokus-Falle: Tab läuft im Fenster um und nie in die Seite dahinter.
  for (let i = 0; i < 25; i += 1) {
    await page.keyboard.press('Tab');
    // (Zwischen letztem und erstem Element liegt bei einem echten Dialogfenster kurz die Leiste des Browsers.)
    expect(await page.evaluate(() => document.activeElement === document.body || document.activeElement?.closest('dialog') !== null)).toBe(true);
  }
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  await expect(knopf).toBeFocused();

  // Von einem Knopf der Seite aus: Der Fokus kehrt genau dorthin zurück.
  const neu = page.getByRole('button', { name: '+ Neu', exact: true });
  await neu.focus();
  await page.keyboard.press('Control+k');
  await expect(dialog).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(neu).toBeFocused();

  // Lange Seite, nach unten gerollt: Die Leiste steht trotzdem im Bild.
  await page.evaluate(() => document.querySelector('main')?.scrollTo(0, 100000));
  await page.evaluate(() => window.scrollTo(0, 100000));
  await page.keyboard.press('Control+k');
  const unten = await dialog.boundingBox();
  expect(unten!.y).toBeGreaterThanOrEqual(0);
  expect(unten!.y + unten!.height).toBeLessThanOrEqual(900);
});

test('Ohne Eingabe: die feste Befehlsliste; Pfeile wählen, Enter öffnet das Formular', async ({ page }) => {
  await leiste(page);
  const vorlagen = page.locator('[data-befehl-vorlage]');
  // Acht Befehle (die „Frage an den Assistenten“ ist die Zeile „Fragen“ selbst).
  await expect(vorlagen).toHaveCount(8);
  await expect(vorlagen.locator('.bl-zeile__titel')).toHaveText([
    'Gehe zu <Seite>',
    'Neu: <Was>',
    'Stand von <Konto> abgleichen',
    'Regel anlegen für <Gegenpartei> → <Kategorie>',
    'Umbuchung vormerken: <Betrag> von <Konto> nach <Konto>',
    'Auswertung: <Bereich> <Zeitraum> je Monat',
    'Erklärungen: <immer / nur neue / nie>',
    'Budget <Bereich> auf <Betrag> setzen',
  ]);
  await expect(page.locator('[data-suche]')).toHaveScreenshot('befehlsleiste-liste.png');

  // Mit den Pfeilen durch Fragen und Befehle: ↑ von oben landet auf dem letzten Befehl.
  const feld = page.getByRole('combobox', FELD);
  await page.keyboard.press('ArrowUp');
  await expect(vorlagen.last()).toHaveAttribute('aria-selected', 'true');
  await expect(feld).toHaveAttribute('aria-activedescendant', (await vorlagen.last().getAttribute('id')) ?? '');
  await page.keyboard.press('ArrowUp');
  await expect(page.locator('[data-befehl-vorlage="erklaerungen"]')).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('Enter');

  // Formular nach den Typen des Kerns: eine Auswahl.
  const formular = page.locator('[data-befehl-formular="erklaerungen"]');
  await expect(formular).toBeVisible();
  const wahl = formular.locator('[data-befehl-feld="modus"]');
  await expect(wahl).toBeFocused();
  await expect(wahl.locator('option')).toHaveText(['Bitte wählen …', 'immer', 'nur neue', 'nie']);
  await wahl.selectOption('nie');
  await page.keyboard.press('Enter');
  // Vorschau aus dem Kern: alt → neu, Wirkung; noch nichts geändert.
  const vorschau = page.locator('[data-befehl-vorschau="erklaerungen"]');
  await expect(vorschau).toContainText('Vorschau · noch nichts geändert');
  await expect(vorschau.locator('.bl-vorschau__alt')).toContainText('nur neue');
  await expect(vorschau.locator('.bl-vorschau__neu')).toContainText('nie');
  await expect(vorschau.locator('[data-befehl-wirkung]')).toContainText('Warnungen („Achtung“, „vorläufig“) und Erklärungen hinter „?“ bleiben immer.');
  // „Zur Suche“ führt zurück, ohne etwas zu ändern.
  await page.getByRole('button', { name: '← Zur Suche' }).click();
  await expect(feld).toBeFocused();
  await expect(vorlagen).toHaveCount(8);
});

test('Getippt ohne KI: Befehl steht über den Treffern; Enter → Vorschau → Übernehmen → Rückgängig', async ({ page }) => {
  await leiste(page);
  const feld = page.getByRole('combobox', FELD);
  await feld.fill('Regel anlegen für Wochenmarkt → Lebensmittel');
  const zeile = page.locator('[data-befehl="regel_anlegen"]');
  await expect(zeile).toHaveAttribute('aria-selected', 'true');
  await expect(zeile).toContainText('Regel anlegen für Wochenmarkt → Lebensmittel');
  await expect(zeile).toContainText('ändert Daten – erst Vorschau, dann „Übernehmen“');
  await page.keyboard.press('Enter');

  const vorschau = page.locator('[data-befehl-vorschau="regel_anlegen"]');
  await expect(vorschau).toContainText('Regel: Gegenpartei „Wochenmarkt“');
  await expect(vorschau).toContainText('5 Buchungen bekommen jetzt die Kategorie Lebensmittel.');
  // Der eine rote Knopf des Fensters hat den Fokus: Enter übernimmt.
  const uebernehmen = page.locator('[data-befehl-uebernehmen]');
  await expect(uebernehmen).toBeFocused();
  await expect(uebernehmen).toHaveClass(/knopf--haupt/);
  await expect(page.locator('dialog[open] .knopf--haupt')).toHaveCount(1);
  await expect(page.locator('[data-suche]')).toHaveScreenshot('befehlsleiste-vorschau.png');
  await page.keyboard.press('Enter');

  // Dialog zu, Meldung mit „Rückgängig“.
  await expect(page.locator('[data-suche]')).toHaveCount(0);
  const meldung = page.locator('[data-meldung-art]').last();
  await expect(meldung).toContainText('Regel „Wochenmarkt“ → Lebensmittel angelegt; 5 Buchungen zugeordnet.');
  await meldung.getByRole('button', { name: 'Rückgängig' }).click();
  await expect(page.locator('[data-meldung-art]').last()).toContainText('Zurückgenommen: Regel „Wochenmarkt“ → Lebensmittel angelegt');
});

test('Angaben fehlen: Formular mit dem Erkannten; die Vorschau nennt, was dagegen spricht', async ({ page }) => {
  await leiste(page);
  const feld = page.getByRole('combobox', FELD);
  // Zwei Girokonten: Das Konto wird nicht geraten.
  await feld.fill('Stand Girokonto 500 €');
  const zeile = page.locator('[data-befehl="stand_abgleichen"]');
  await expect(zeile).toContainText('Es fehlt noch: Konto');
  await page.keyboard.press('Enter');
  const formular = page.locator('[data-befehl-formular="stand_abgleichen"]');
  await expect(formular.locator('[data-befehl-feld="stand"]')).toHaveValue('500,00');
  await expect(formular.locator('[data-befehl-feld="konto"]')).toHaveValue('');
  // Der Tag ist ein Datumsfeld mit Kalender.
  await expect(formular.locator('.datumfeld, [data-datumfeld]').first()).toBeVisible();

  // Ein Stand, der nicht passt: keine Ausführung aus der Leiste, Sprung ins Konto.
  await feld.fill('Stand von Girokonto Lena abgleichen: 1.000,00 €');
  await expect(page.locator('[data-befehl="stand_abgleichen"]')).toContainText('Girokonto Lena');
  await page.keyboard.press('Enter');
  const vorschau = page.locator('[data-befehl-vorschau="stand_abgleichen"]');
  await expect(vorschau.locator('.bl-vorschau__alt')).toContainText('gerechnet 1.046,15 €');
  await expect(vorschau.locator('.bl-vorschau__neu')).toContainText('laut Banking-App 1.000,00 €');
  await expect(vorschau.locator('[data-befehl-achtung]')).toContainText('Das entscheiden Sie im Konto');
  await expect(page.locator('[data-befehl-uebernehmen]')).toHaveCount(0);
  await expect(page.locator('[data-befehl-sprung]')).toHaveText('Im Konto entscheiden →');

  // Budget: Vorschau alt → neu mit Wirkung, Übernehmen, Meldung mit „Rückgängig“.
  await feld.fill('Budget Lebensmittel auf 500 € setzen');
  await page.locator('[data-befehl="budget_setzen"]').waitFor();
  await page.keyboard.press('Enter');
  const budget = page.locator('[data-befehl-vorschau="budget_setzen"]');
  await expect(budget).toContainText('Budget für Lebensmittel · ab November 2026');
  await expect(budget.locator('.bl-vorschau__alt')).toContainText('850 € im Monat');
  await expect(budget.locator('.bl-vorschau__neu')).toContainText('500 € im Monat');
  await expect(budget).toContainText('Schon 281,97 € über diesem Budget – frei bleibt bis Monatsende nichts.');
  await expect(budget).toContainText('Übrig laut Plan: 2.389,42 € statt 2.039,42 €.');
  await expect(page.locator('[data-befehl-achtung]')).toHaveCount(0);
  await expect(page.locator('[data-befehl-uebernehmen]')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-suche]')).toHaveCount(0);
  const meldung = page.locator('[data-meldung-art]').last();
  await expect(meldung).toContainText('Budget Lebensmittel: 500 € statt 850 € – ab November 2026.');
  await meldung.getByRole('button', { name: 'Rückgängig' }).click();
  await expect(page.locator('[data-meldung-art]').last()).toContainText('Zurückgenommen');
});

test('Befehle, die nichts ändern, öffnen sofort: Seite, „+ Neu“, Auswertung', async ({ page }) => {
  await leiste(page);
  const feld = page.getByRole('combobox', FELD);
  await feld.fill('gehe zu monatsabschluss');
  await expect(page.locator('[data-befehl="gehe_zu"]')).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-suche]')).toHaveCount(0);
  await expect(page.locator('main .kopf h1')).toHaveText('Monatsabschluss');

  await page.keyboard.press('Control+k');
  await feld.fill('neue buchung');
  await expect(page.locator('[data-befehl="neu"]')).toContainText('Neu: Buchung');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('dialog', { name: 'Neu: Buchung' })).toBeVisible();
  await page.keyboard.press('Escape');

  await page.keyboard.press('Control+k');
  await feld.fill('Auswertung: Lebensmittel dieses Jahr je Monat');
  await page.locator('[data-befehl="auswertung"]').waitFor();
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-suche]')).toHaveCount(0);
  await expect(page.locator('main .kopf h1')).toHaveText('Auswertungen');
});

test('Mit KI: natürliche Sprache → ein Befehl aus der Liste, Schritte, Vorschau, Übernehmen', async ({ page }) => {
  await leiste(page, '&ki=1&tempo=schnell');
  const feld = page.getByRole('combobox', FELD);
  await feld.fill('Das Tagesgeld steht laut App bei 4.500 €');
  await expect(page.locator('[data-assistent-frage]')).toBeVisible();
  await page.keyboard.press('Enter');
  const vorschau = page.locator('[data-befehl-vorschau="stand_abgleichen"]');
  await expect(vorschau).toBeVisible();
  await expect(vorschau).toContainText('Stand von Tagesgeld abgleichen: 4.500,00 €');
  // Fortschritt in Schritten.
  await expect(page.locator('[data-befehl-schritte] li')).toHaveText([
    'Eingabe gelesen',
    'Die KI hat geantwortet',
    'Befehl gewählt: Stand von Tagesgeld abgleichen: 4.500,00 €',
    'Angaben geprüft',
    'Vorschau gerechnet – noch nichts geändert',
  ]);
  await expect(vorschau.locator('[data-befehl-wirkung]')).toContainText('Belegt bis 30.11.2026 laut Banking-App.');
  await expect(page.locator('[data-suche]')).toHaveScreenshot('befehlsleiste-ki-vorschau.png');
  await page.locator('[data-befehl-uebernehmen]').click();
  await expect(page.locator('[data-meldung-art]').last()).toContainText('Der Stand von „Tagesgeld“ passt: 4.500,00 € am 30.11.2026.');
  await expect(page.locator('[data-meldung-art]').last().getByRole('button', { name: 'Rückgängig' })).toBeVisible();
});

test('Mit KI: ein erfundener Betrag wird verworfen und genannt – das Formular fragt nach', async ({ page }) => {
  await leiste(page, '&ki=1&tempo=schnell');
  const feld = page.getByRole('combobox', FELD);
  await feld.fill('Tagesgeld abgleichen, es sind etwa 4.400 €');
  // Der Kern erkennt den Befehl schon an Stichworten; „Fragen“ schickt die Eingabe an die KI.
  await page.locator('[data-assistent-frage]').click();
  const verworfen = page.locator('[data-befehl-verworfen]');
  await expect(verworfen).toContainText('„4.500,00“ steht nicht in Ihrer Eingabe – Beträge nennt nur der Mensch.');
  const formular = page.locator('[data-befehl-formular="stand_abgleichen"]');
  await expect(formular.locator('[data-befehl-feld="stand"]')).toHaveValue('');
  await expect(formular.locator('[data-befehl-feld="konto"] option:checked')).toHaveText('Tagesgeld');
  await expect(page.locator('[data-suche]')).toHaveScreenshot('befehlsleiste-verworfen.png');
});

test('Mit KI: eine Frage geht weiter an den Assistenten (wie bisher)', async ({ page }) => {
  await leiste(page, '&ki=1&tempo=schnell');
  await page.getByRole('combobox', FELD).fill('Wann ist die Kfz-Versicherung fällig?');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-assistent-antwort="antwort"]')).toBeVisible();
  await expect(page.locator('[data-befehl-bereich]')).toHaveCount(0);
});

test('„+ Neu“ ist ein geteilter Knopf mit Kürzel; Strg N öffnet die Auswahl', async ({ page }) => {
  await start(page);
  const neu = page.getByRole('button', { name: '+ Neu', exact: true });
  await expect(neu.locator('kbd')).toHaveText('Strg N');
  await page.keyboard.press('Control+n');
  await expect(page.getByRole('dialog', { name: 'Neu anlegen' })).toBeVisible();
  await page.keyboard.press('Escape');
  // Der Pfeil daneben öffnet das Formular direkt.
  await page.getByRole('button', { name: 'Neu anlegen: Art wählen' }).click();
  await page.locator('[data-neu-direkt="vertrag"]').click();
  await expect(page.locator('[data-neu-dialog="vertrag"]')).toBeVisible();
});

for (const [name, schema, breite] of [
  ['dunkel', 'dark', 1440],
  ['schmal', 'light', 900],
] as const) {
  test(`Bild: Vorschau eines Befehls (${name})`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: schema, reducedMotion: 'reduce' });
    await page.setViewportSize({ width: breite, height: 900 });
    await leiste(page);
    await page.getByRole('combobox', FELD).fill('Umbuchung vormerken: 200 € von Girokonto Tom nach Tagesgeld am 15.12.2026');
    await page.locator('[data-befehl="umbuchung_vormerken"]').waitFor();
    await page.keyboard.press('Enter');
    await expect(page.locator('[data-befehl-vorschau]')).toContainText('Das Programm überweist nichts');
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
    await expect(page.locator('[data-suche]')).toHaveScreenshot(`befehlsleiste-vorschau-${name}.png`);
  });
}
