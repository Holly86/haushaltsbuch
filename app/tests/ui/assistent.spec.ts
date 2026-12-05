import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffne, oeffneSeite } from './hilfen';

// Schritt 8 · A · Assistent „Suchen oder fragen …“ (docs/PLAN-SCHRITT-8.md). Daten: Beispielhaushalt
// aus dem Kern (vorschau-daten.json › assistent) – Antworten mit KI sind vorbereitete, unordentliche
// Antworten eines lokalen Modells, vom Kern gelesen und geprüft. ?ki=1 spielt „KI an“,
// &tempo=schnell kürzt das Warten, &tempo=halt bleibt beim Warten stehen.

const FELD = { name: 'Suchbegriff' } as const;

async function oeffnen(page: Page, adresse = ''): Promise<void> {
  await oeffne(page, `zustand=offen&seite=start${adresse}`);
  await page.locator('[data-kennzahl]').first().waitFor();
  await page.keyboard.press('Control+k');
  await expect(page.getByRole('combobox', FELD)).toBeFocused();
  await page.locator('[data-assistent-hinweis]').waitFor();
}

async function fragen(page: Page, frage: string): Promise<void> {
  await page.getByRole('combobox', FELD).fill(frage);
  await expect(page.locator('[data-assistent-frage]')).toBeVisible();
  await page.keyboard.press('Enter');
}

test('Suche bleibt Suche; eine Bitte steht oben und ist mit Enter gewählt', async ({ page }) => {
  await oeffnen(page);
  const dialog = page.getByRole('dialog', { name: 'Suchen oder fragen' });
  await expect(dialog).toBeVisible();
  // Ohne Eingabe: Beispiele zum Fragen, ehrlicher Hinweis „KI aus“.
  await expect(page.locator('[data-assistent-hinweis]')).toContainText('KI aus: Fragen erkennt das Programm an Stichworten');
  await expect(page.locator('.as-beispiel')).toHaveCount(4);

  // Ein Suchbegriff: Treffer zuerst und gewählt, „Fragen“ steht darunter.
  await page.getByRole('combobox', FELD).fill('möbelhaus');
  await expect(page.locator('.suche__treffer').first()).toHaveAttribute('aria-selected', 'true');
  await expect(page.locator('[data-assistent-frage="unten"]')).toHaveAttribute('aria-selected', 'false');

  // Eine Bitte: „Fragen“ oben und gewählt; die Treffer bleiben darunter.
  await page.getByRole('combobox', FELD).fill('Wann ist die Kfz-Versicherung fällig?');
  await expect(page.locator('[data-assistent-frage="oben"]')).toHaveAttribute('aria-selected', 'true');
  await expect(page.locator('[data-assistent-frage]')).toContainText('Ohne KI: das Programm erkennt Stichworte');
  await page.keyboard.press('Enter');
  const karte = page.locator('[data-assistent-antwort="antwort"]');
  await expect(karte).toContainText('Nächste Zahlung: 15.12.2026 · 412,80 € (einmal im Jahr).');
  await expect(karte).toContainText('Kündigen bis 30.11.2026 (heute) zum 31.12.2026');
  await expect(karte).toContainText('Vom Programm an Stichworten erkannt.');
  // „Vertrag ansehen →“ springt zum Vertrag und schließt den Dialog.
  await karte.getByRole('button', { name: 'Vertrag ansehen →' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole('heading', { name: 'Kfz-Versicherung' }).first()).toBeVisible();
});

test('ohne KI: „Tanken“ wird mit Enter auf „Fragen“ eine Auswertung mit Zahlen aus dem Kern', async ({ page }) => {
  await oeffnen(page);
  await page.getByRole('combobox', FELD).fill('Tanken');
  await page.locator('.suche__treffer').first().waitFor();
  // „Tanken“ ist ein Suchbegriff: erst Treffer; mit Pfeil nach oben (rundherum) auf „Fragen“.
  await page.keyboard.press('ArrowUp');
  await expect(page.locator('[data-assistent-frage="unten"]')).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('Enter');
  const karte = page.locator('[data-assistent-antwort="auswertung"]');
  await expect(karte.locator('h3')).toHaveText('Ausgaben für Tanken je Monat');
  await expect(karte.locator('.as-verstanden')).toContainText('Kategorie: Mobilität › Tanken');
  // Vorläufig bleibt sichtbar; die Summe ist eine Kennzahl mit Rechenweg.
  await expect(karte.locator('.hinweis--achtung')).toContainText('Vorläufig');
  const summe = karte.locator('.kennzahl__wert--knopf');
  await expect(summe).toContainText('−379,57 €');
  await summe.click();
  await expect(page.getByRole('dialog', { name: /wie gerechnet/ })).toBeVisible();
  await page.keyboard.press('Escape');
  // Kein Hauptknopf: eine Auswertung ändert nichts und braucht keinen.
  await expect(page.locator('[data-assistent-knopf]')).toHaveCount(0);
});

test('mit KI: Status während des Wartens, Abbrechen, dann Antwort; geschlossen kommt sie als Meldung', async ({ page }) => {
  await oeffnen(page, '&ki=1&tempo=halt');
  await expect(page.locator('[data-assistent-hinweis]')).toContainText('lokales Modell');
  await fragen(page, 'Zeig mir die Tankkosten');
  const status = page.locator('[data-assistent-status]');
  await expect(status).toContainText('Der Assistent arbeitet an „Zeig mir die Tankkosten“');
  await expect(page.locator('[data-assistent-schritt]')).toContainText('Eine Frage an die KI · Das Modell antwortet seit 2 s');
  // Andere Seiten bleiben benutzbar: Die Statusanzeige unten rechts steht auch da.
  await expect(page.locator('[data-ki-status]')).toContainText('Frage an den Assistenten');
  await status.getByRole('button', { name: 'Abbrechen' }).click();
  const karte = page.locator('[data-assistent-antwort]');
  await expect(karte).toContainText('Abgebrochen – die KI wurde nicht weiter gefragt.');
  await expect(page.locator('[data-ki-status]')).toHaveCount(0);

  // Neu fragen und den Dialog schließen: Die Antwort kommt als Meldung mit „Ansehen →“.
  await oeffnen(page, '&ki=1&tempo=schnell');
  await fragen(page, 'Wie viel ist auf dem Tagesgeld?');
  await page.keyboard.press('Escape');
  const meldung = page.locator('[data-meldung-art]').filter({ hasText: 'Antwort auf „Wie viel ist auf dem Tagesgeld?“' });
  await expect(meldung).toBeVisible();
  await meldung.getByRole('button', { name: 'Ansehen →' }).click();
  const antwort = page.locator('[data-assistent-antwort="antwort"]');
  await expect(antwort.locator('[data-kennzahl]')).toHaveText('4.500,00 €');
  // Gleiche Zahl wie auf dem Start (Konten): gleicher Name, gleicher Wert.
  const imDialog = await kennzahlen(page);
  const schluessel = await antwort.locator('[data-kennzahl]').getAttribute('data-kennzahl');
  expect(imDialog[schluessel ?? '']?.every((t) => t === '4.500,00 €')).toBe(true);
});

test('mit KI: unordentliche Antwort wird ein vorausgefülltes Vertragsformular; erfundener Anbieter verworfen', async ({ page }) => {
  await oeffnen(page, '&ki=1&tempo=schnell');
  await fragen(page, 'Lege einen Vertrag für die neue Handyrechnung an, 19,99 € im Monat');
  const karte = page.locator('[data-assistent-antwort="vertrag"]');
  await expect(karte).toContainText('Betrag: 19,99 € – aus Ihrer Frage');
  await expect(page.locator('[data-assistent-verworfen]')).toContainText('Den Anbieter „Funkhaus AG“ nennt Ihre Frage nicht');
  // Genau ein roter Knopf im Dialog; er öffnet nur das Formular – gespeichert wird dort.
  await expect(page.locator('dialog[open] .knopf--haupt')).toHaveCount(1);
  await page.locator('[data-assistent-knopf]').click();
  const formular = page.locator('[data-assistent-formular="vertrag"]');
  await expect(formular).toBeVisible();
  await expect(formular.getByLabel('Name')).toHaveValue('Handyrechnung');
  await expect(formular.getByLabel('Betrag je Zahlung in €')).toHaveValue('19,99');
  await expect(formular.getByLabel('Anbieter')).toHaveValue('');
  await expect(formular).toContainText('Vom Assistenten vorausgefüllt – bitte prüfen.');
  // Review 4: Die Frage nennt keinen Tag – die erste Fälligkeit bleibt leer und ist Pflicht (nicht „heute“).
  const erste = formular.locator('[data-vertrag-feld="erste_faelligkeit"]');
  await expect(erste).toHaveValue('');
  await expect(erste).toHaveAttribute('required', '');
  await formular.getByRole('button', { name: 'Speichern' }).click();
  await expect(formular).toBeVisible();
  await erste.fill('01.12.2026');
  await formular.getByRole('button', { name: 'Speichern' }).click();
  await expect(page.locator('[data-assistent-formular]')).toHaveCount(0);
  await expect(page.locator('[data-meldung-art]').first()).toContainText('Handyrechnung');
});

test('Regel, Sparziel, Planposten und Kauf öffnen die vorhandenen Formulare vorausgefüllt', async ({ page }) => {
  const faelle: [string, string, (p: Page) => Promise<void>][] = [
    [
      'Ordne alle Wochenmarkt-Buchungen Lebensmittel zu',
      'Regel prüfen und anlegen …',
      async (p) => {
        const d = p.getByRole('dialog', { name: 'Neue Regel' });
        await expect(d.getByRole('textbox', { name: 'Gegenpartei' })).toHaveValue('Wochenmarkt');
        await expect(d).toContainText('Alle 5 passenden Buchungen haben die Kategorie schon; die Regel wirkt nur für künftige.');
        await expect(d).toContainText('Vom Assistenten vorausgefüllt – bitte prüfen.');
        // Review 4: Fußleiste wie die übrigen Formulare – „Abbrechen“ und ein roter „Speichern“.
        await expect(d.locator('.knopf--haupt')).toHaveCount(1);
        await expect(d.locator('.knopf--haupt')).toHaveText('Speichern');
        await expect(d.getByRole('button', { name: 'Abbrechen' })).toBeVisible();
      },
    ],
    [
      'Ich möchte bis 30.06.2027 für den Urlaub 1.500 € sparen',
      'Sparziel anlegen …',
      async (p) => {
        const d = p.getByRole('dialog', { name: 'Neue Rücklage' });
        // Review 4: Auch das Sparziel sagt, dass es vorausgefüllt ist.
        await expect(d).toHaveAttribute('data-assistent-formular', 'ziel');
        await expect(d).toContainText('Vom Assistenten vorausgefüllt – bitte prüfen.');
        await expect(d.getByLabel('Ziel in € (leer = ohne Ziel)')).toHaveValue('1.500,00');
        await expect(d.getByLabel('Fällig am (leer = ohne Termin)')).toHaveValue('30.06.2027');
      },
    ],
    [
      'Plane ab Januar 50 € Taschengeld im Monat ein',
      'Planposten anlegen …',
      async (p) => {
        const d = p.locator('[data-assistent-formular="planposten"]');
        await expect(d.getByLabel('Name')).toHaveValue('Taschengeld');
        await expect(d.getByLabel('Gilt ab (Datum)')).toHaveValue('01.01.2027');
      },
    ],
    [
      'Erfasse den Kauf eines Fernsehers für 899 € mit 2 Jahre Garantie',
      'Kauf erfassen …',
      async (p) => {
        const d = p.locator('[data-assistent-formular="kauf"]');
        await expect(d.getByRole('textbox', { name: 'Gegenstand', exact: true })).toHaveValue('Fernseher');
        await expect(d.getByLabel('Herstellergarantie')).toHaveValue('24');
        // Review 4: Ohne genannten Tag bleibt das Kaufdatum leer (der Kern verlangt es beim Speichern), nicht „heute“.
        await expect(d.getByLabel('Kaufdatum')).toHaveValue('');
      },
    ],
  ];
  for (const [frage, knopf, pruefen] of faelle) {
    await oeffnen(page, '&ki=1&tempo=schnell');
    await fragen(page, frage);
    // Eine Regel, deren Buchungen die Kategorie schon haben, bewirkt sofort nichts: Knopf umrandet.
    await expect(page.locator('[data-assistent-knopf]')).toHaveClass(knopf.startsWith('Regel') ? /^knopf$/ : /knopf--haupt/);
    await page.getByRole('button', { name: knopf }).click();
    await pruefen(page);
    await page.keyboard.press('Escape');
    await expect(page.locator('dialog[open]')).toHaveCount(0);
  }
});

test('Kündigen und Überweisen führt der Assistent nie aus', async ({ page }) => {
  await oeffnen(page, '&ki=1&tempo=schnell');
  await fragen(page, 'Kündige die Kfz-Versicherung');
  const karte = page.locator('[data-assistent-antwort="ablehnen"]');
  await expect(karte).toContainText('Kündigen löst das Programm nie selbst aus.');
  await expect(page.locator('[data-assistent-knopf]')).toHaveCount(0);
  await expect(karte.getByRole('button', { name: 'Vertrag „Kfz-Versicherung“ ansehen →' })).toBeVisible();
  // Die KI wurde gar nicht gefragt: keine Statusanzeige.
  await expect(page.locator('[data-ki-status]')).toHaveCount(0);
});

test('Bilder: Antwort hell, dunkel und 900 px', async ({ page }) => {
  await oeffnen(page, '&ki=1&tempo=schnell');
  await fragen(page, 'Lege einen Vertrag für die neue Handyrechnung an, 19,99 € im Monat');
  await page.locator('[data-assistent-antwort="vertrag"]').waitFor();
  await expect(page.locator('dialog[open]')).toHaveScreenshot('assistent-vertrag.png');

  await page.emulateMedia({ colorScheme: 'dark' });
  await page.getByRole('combobox', FELD).fill('Wann ist die Kfz-Versicherung fällig?');
  await page.keyboard.press('Enter');
  await page.locator('[data-assistent-antwort="antwort"]').waitFor();
  await expect(page.locator('dialog[open]')).toHaveScreenshot('assistent-faellig-dunkel.png');

  await page.setViewportSize({ width: 900, height: 900 });
  await page.emulateMedia({ colorScheme: 'light' });
  await oeffnen(page, '&ki=1&tempo=halt');
  await fragen(page, 'Zeig alle Buchungen bei REWE im November');
  await page.locator('[data-assistent-status]').waitFor();
  await expect(page.locator('[data-assistent-schritt]')).toContainText('seit 2 s');
  await expect(page).toHaveScreenshot('assistent-status-900.png');
  const breite = await page.evaluate(() => document.documentElement.scrollWidth);
  expect(breite).toBeLessThanOrEqual(900);
});

test('Tastatur: Pfeil nach unten wählt ein Beispiel, Enter fragt, Esc schließt und der Fokus kehrt zurück', async ({ page }) => {
  await oeffneSeite(page, 'start');
  await page.locator('[data-kennzahl]').first().waitFor();
  // Strg K von der Seite aus: Nach Esc steht der Fokus auf „Suchen oder fragen“ in der Kopfleiste.
  await page.keyboard.press('Control+k');
  const feld = page.getByRole('combobox', FELD);
  await expect(feld).toBeFocused();
  await page.locator('.as-beispiel').first().waitFor();
  // Anfangs ist nichts gewählt: Enter auf dem leeren Feld fragt nichts.
  await expect(page.locator('.as-beispiel[aria-selected="true"]')).toHaveCount(0);
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-assistent-antwort]')).toHaveCount(0);
  // ↓ wählt das erste Beispiel (Option der Liste), ↓ ↑ bleiben im Feld.
  await page.keyboard.press('ArrowDown');
  const erstes = page.locator('.as-beispiel').first();
  await expect(erstes).toHaveAttribute('aria-selected', 'true');
  await expect(feld).toHaveAttribute('aria-activedescendant', (await erstes.getAttribute('id')) ?? '');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowUp');
  await expect(erstes).toHaveAttribute('aria-selected', 'true');
  await expect(feld).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-assistent-antwort="antwort"]')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Suchen oder fragen · Strg K' })).toBeFocused();

  // Wieder offen: „Zuletzt gefragt“ steht vorn in derselben Liste.
  await page.keyboard.press('Control+k');
  await page.locator('.as-beispiel').first().waitFor();
  await expect(page.locator('.as-vorschlaege')).toContainText('Zuletzt gefragt');
  await page.keyboard.press('ArrowDown');
  await expect(page.locator('.as-beispiel').first()).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('button', { name: 'Suchen oder fragen · Strg K' })).toBeFocused();
});

test('ohne KI: „Kauf eines Fernsehers“ wird „Fernseher“, das Kaufdatum bleibt leer', async ({ page }) => {
  await oeffnen(page);
  await fragen(page, 'Erfasse den Kauf eines Fernsehers für 899 € mit 2 Jahre Garantie');
  const karte = page.locator('[data-assistent-antwort="kauf"]');
  await expect(karte.locator('.as-verstanden')).toContainText('Gegenstand: Fernseher');
  await expect(karte.locator('.as-verstanden')).not.toContainText('Fernsehers');
  await expect(karte.locator('.as-verstanden')).toContainText('Gekauft am: bitte eintragen');
});

test('mit KI: eine neue Frage ersetzt die laufende; „Abbrechen“ trifft die neue', async ({ page }) => {
  await oeffnen(page, '&ki=1&tempo=halt');
  await fragen(page, 'Zeig mir die Tankkosten');
  const status = page.locator('[data-assistent-status]');
  await expect(status).toContainText('„Zeig mir die Tankkosten“');
  // Neue Frage, während die erste noch wartet: Die erste ist abgebrochen, angezeigt wird die zweite.
  await fragen(page, 'Wie viel ist auf dem Tagesgeld?');
  await expect(status).toContainText('„Wie viel ist auf dem Tagesgeld?“');
  await expect(page.locator('[data-ki-status]')).toContainText('Frage an den Assistenten');
  // „Abbrechen“ steht im Dialog und wirkt auf die gezeigte (zweite) Frage.
  await status.getByRole('button', { name: 'Abbrechen' }).click();
  const karte = page.locator('[data-assistent-antwort]');
  await expect(karte).toContainText('Abgebrochen – die KI wurde nicht weiter gefragt.');
  await expect(karte).toContainText('Tagesgeld');
  await expect(page.locator('[data-ki-status]')).toHaveCount(0);
});
