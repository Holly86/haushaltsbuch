import { expect, test, type Page } from '@playwright/test';
import { oeffne, oeffneSeite } from './hilfen';

// Schritt 7 · B Konten und Laden (docs/PLAN-SCHRITT-7.md):
// - Laden und Fehler überall: Balken unter der Kopfleiste, „Lädt …“ im Seitenbereich nach 1 s,
//   Fehler mit „Erneut laden“ – nachgespielt mit einem langsamen und einem scheiternden Aufruf.
// - Kreditkarte: Feld „Kartennummer“ statt IBAN (Rückmeldung: maskierte Nummer im Feld IBAN).
// - Bankzeichen (Kürzel im farbigen Kreis) und eigenes Bild je Konto.

/** Rückmeldung unten rechts (teile/Meldungen). */
function meldung(page: Page) {
  return page.locator('.meldungen .meldung').last();
}

/** Ein kleines, echtes PNG (Kreis auf Fläche), im Browser gezeichnet. */
async function bildDatei(page: Page): Promise<Buffer> {
  const daten = await page.evaluate(() => {
    const c = document.createElement('canvas');
    c.width = 200;
    c.height = 120;
    const g = c.getContext('2d');
    if (!g) return '';
    g.fillStyle = '#2f6f73';
    g.fillRect(0, 0, 200, 120);
    g.fillStyle = '#f2c14e';
    g.beginPath();
    g.arc(100, 60, 40, 0, Math.PI * 2);
    g.fill();
    return c.toDataURL('image/png').split(',')[1] ?? '';
  });
  return Buffer.from(daten, 'base64');
}

test.describe('Laden und Fehler', () => {
  test('langsamer Aufruf: Balken, nach 1 s „Lädt …“, dann die Seite', async ({ page }) => {
    await oeffne(page, 'zustand=offen&seite=geld&reiter=konten&langsam=konten_ansicht:3500');
    // Der Balken kommt nach 300 ms, „Lädt …“ erst nach 1 s ohne Inhalt.
    await expect(page.locator('[data-ladebalken]')).toBeVisible();
    const laedt = page.locator('[data-laden-seite]');
    await expect(laedt).toBeVisible();
    await expect(laedt).toContainText('Lädt …');
    await expect(page.locator('[data-seitenbereich]')).toHaveAttribute('aria-busy', 'true');
    await expect(page).toHaveScreenshot('seite-laedt.png');
    // Danach die Tabelle; Balken und „Lädt …“ verschwinden.
    await expect(page.locator('[data-konto-zeile]').first()).toBeVisible({ timeout: 8000 });
    await expect(laedt).toHaveCount(0);
    await expect(page.locator('[data-ladebalken]')).toHaveCount(0);
  });

  test('schneller Aufruf: kein „Lädt …“', async ({ page }) => {
    await oeffneSeite(page, 'konten');
    await page.waitForTimeout(1300);
    await expect(page.locator('[data-laden-seite]')).toHaveCount(0);
    await expect(page.locator('[data-lade-fehler], [data-lade-leer]')).toHaveCount(0);
  });

  test('scheiternder Aufruf: Fehler mit „Erneut laden“, danach die Seite', async ({ page }) => {
    await oeffne(page, 'zustand=offen&seite=geld&reiter=konten&fehlschlag=konten_ansicht:1500');
    const fehler = page.locator('[data-lade-fehler]');
    await expect(fehler).toBeVisible();
    await expect(fehler).toContainText('Diese Seite konnte nicht geladen werden.');
    await expect(fehler).toContainText('scheitert absichtlich');
    // Der Satz steht nur einmal da.
    await expect(page.getByText('scheitert absichtlich')).toHaveCount(1);
    await expect(page).toHaveScreenshot('seite-fehler.png');
    // Die Störung ist vorbei: „Erneut laden“ holt die Seite.
    await page.waitForTimeout(1600);
    await fehler.getByRole('button', { name: 'Erneut laden' }).click();
    await expect(page.locator('[data-konto-zeile]').first()).toBeVisible();
    await expect(fehler).toHaveCount(0);
  });

  test('Start: auch ohne eigene Seite gilt „Lädt …“ und der Fehler', async ({ page }) => {
    await oeffne(page, 'zustand=offen&seite=start&fehlschlag=start_ansicht:1500');
    await expect(page.locator('[data-lade-fehler]')).toBeVisible();
    await page.waitForTimeout(1600);
    await page.getByRole('button', { name: 'Erneut laden' }).click();
    await expect(page.locator('[data-kennzahl]').first()).toBeVisible();
    await expect(page.locator('[data-lade-fehler]')).toHaveCount(0);
  });
});

test.describe('Kreditkarte', () => {
  test('+ Neu › Konto: Kreditkarte mit maskierter Nummer wie auf der Abrechnung – kein IBAN-Fehler', async ({ page }) => {
    await oeffneSeite(page, 'konten');
    await page.locator('[data-konto-neu]').click();
    const formular = page.locator('[data-konto-formular]');
    await formular.getByRole('textbox', { name: 'Name' }).fill('Reisekarte');
    await formular.getByRole('textbox', { name: 'Bank' }).fill('Erfundene Bank');
    // Ohne Kreditkarte gibt es kein Feld „Kartennummer“.
    await expect(formular.locator('[data-feld="kartennummer"]')).toHaveCount(0);
    await formular.getByRole('combobox', { name: 'Art' }).selectOption('kreditkarte');
    const karte = formular.getByRole('textbox', { name: 'Kartennummer' });
    await expect(karte).toBeVisible();
    await expect(formular.getByText('IBAN (nur, wenn die Karte ein eigenes Konto hat)')).toBeVisible();
    await karte.fill('510000XXXXXX4711');
    await page.getByRole('button', { name: 'Konto anlegen' }).click();
    await expect(meldung(page)).toContainText('Konto „Reisekarte“ angelegt.');
    await expect(formular).toHaveCount(0);
    await expect(page.getByText('Die IBAN beginnt mit')).toHaveCount(0);
  });

  test('Kreditkarte im Beispielhaushalt: Kartennummer statt IBAN', async ({ page }) => {
    await oeffneSeite(page, 'einstellungen&reiter=konten-und-banken');
    const zeile = page.locator('[data-konto-verwaltung="5"]');
    await expect(zeile.locator('[data-konto-nummer]')).toHaveText('Consors Finanz · Karte 5100 00•• •••• 4711');
    await zeile.click();
    const dialog = page.locator('[data-seitenpanel]');
    await expect(dialog.getByRole('textbox', { name: 'Kartennummer' })).toHaveValue('5100 00•• •••• 4711');
    await expect(dialog.getByRole('textbox', { name: /^IBAN/ })).toHaveValue('');
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('konto-kreditkarte.png');
  });
});

test.describe('Bankzeichen und eigenes Bild', () => {
  test('Konten, Konto-Dialog und Buchungen zeigen das Bankzeichen', async ({ page }) => {
    await oeffneSeite(page, 'konten');
    const kuerzel = await page
      .locator('[data-konto-zeile] [data-bankzeichen]')
      .evaluateAll((alle) => alle.map((e) => e.getAttribute('data-bankzeichen')));
    expect(kuerzel).toEqual(['S', 'DKB', 'CB', 'OB', 'CF', '€']);
    // Kürzel ist Schmuck: Vorleser lesen nur den Namen.
    await expect(page.locator('[data-konto-zeile="1"] .bankzeichen')).toHaveAttribute('aria-hidden', 'true');
    await expect(page.locator('[data-konto-zeile="5"] [data-konto-nummer]')).toContainText('Karte 5100 00•• •••• 4711');
    await expect(page).toHaveScreenshot('konten-bankzeichen.png');

    await page.locator('[data-konto-zeile="5"]').click();
    const dialog = page.locator('[data-seitenpanel]');
    await expect(dialog.locator('.bankzeichen--gross')).toHaveText('CF');
    await page.keyboard.press('Escape');

    await page.goto('/?zustand=offen&seite=geld&reiter=buchungen');
    await page.locator('[data-buchung-zeile]').first().waitFor();
    await expect(page.locator('[data-buchung-zeile] .bu-konto-zelle .bankzeichen--klein').first()).toBeVisible();
  });

  test('eigenes Bild wählen, speichern, wieder entfernen', async ({ page }) => {
    await oeffneSeite(page, 'einstellungen&reiter=konten-und-banken');
    await page.locator('[data-konto-verwaltung="1"]').click();
    const dialog = page.locator('[data-seitenpanel]');
    await dialog.locator('[data-bild-datei]').setInputFiles({
      name: 'eigenes-bild.png',
      mimeType: 'image/png',
      buffer: await bildDatei(page),
    });
    // Verkleinert auf 96 px und gleich als Vorschau zu sehen.
    const vorschau = dialog.locator('[data-konto-bild] img');
    await expect(vorschau).toBeVisible();
    expect(await vorschau.evaluate((b: HTMLImageElement) => [b.naturalWidth, b.naturalHeight])).toEqual([96, 96]);
    await dialog.getByRole('button', { name: 'Änderungen speichern' }).click();
    await expect(meldung(page)).toContainText('Gemeinschaftskonto');
    await expect(dialog).toHaveCount(0);
    await expect(page.locator('[data-konto-verwaltung="1"] [data-bankzeichen="bild"]')).toBeVisible();

    // Entfernen: wieder das Kürzel.
    await page.locator('[data-konto-verwaltung="1"]').click();
    await page.locator('[data-seitenpanel] [data-bild-entfernen]').click();
    await page.getByRole('button', { name: 'Änderungen speichern' }).click();
    await expect(page.locator('[data-konto-verwaltung="1"] [data-bankzeichen="S"]')).toBeVisible();
  });
});
