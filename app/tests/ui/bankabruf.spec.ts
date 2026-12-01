import { expect, test, type Page } from '@playwright/test';
import { oeffneSeite, unterseite } from './hilfen';

/** V3: Bankabruf, Paperless und Ordner stehen im Eingang im Abschnitt „Quellen“ – aufklappen. */
async function quellenOeffnen(page: Page) {
  const knopf = page.locator('[data-quellen] .abschnitt__knopf');
  await knopf.waitFor();
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
}

// S3 · Bankabruf (FinTS). Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json).
// Der Abruf wird in der Vorschau nur nachgespielt (keine Bank, kein Netz). PIN „00000“ gilt als falsch.

async function oeffneEingang(page: Page) {
  await oeffneSeite(page, 'eingang');
  await page.locator('[data-bankabruf]').waitFor();
  await quellenOeffnen(page);
}

async function oeffneKontoPanel(page: Page, name: RegExp) {
  await oeffneSeite(page, 'einstellungen');
  await unterseite(page, 'Konten und Banken').click();
  await page.getByRole('button', { name }).first().click();
  await page.locator('[data-bankzugang]').waitFor();
}

async function produktnummerEintragen(page: Page) {
  const panel = page.locator('[data-bankzugang]');
  await panel.getByLabel('FinTS-Produktnummer (für alle Konten)').fill('ERFUNDEN0001');
  await panel.getByRole('button', { name: 'Produktnummer speichern' }).click();
  await expect(panel.locator('[data-meldung="gut"]')).toHaveText('Produktnummer gespeichert.');
  await expect(panel.getByText('eingetragen', { exact: true })).toBeVisible();
}

async function zumEingang(page: Page) {
  // Der Dialog des Kontos liegt über der Seite; erst schließen.
  if ((await page.locator('[data-seitenpanel]').count()) > 0) await page.keyboard.press('Escape');
  await page.getByRole('navigation', { name: 'Bereiche' }).getByRole('button', { name: 'Eingang' }).click();
  await page.locator('[data-bankabruf]').waitFor();
  await quellenOeffnen(page);
}

test.describe('Bildvergleich Bankabruf', () => {
  test('bankabruf-karte', async ({ page }) => {
    await oeffneEingang(page);
    await page.mouse.move(700, 5);
    await expect(page.locator('[data-bankabruf]')).toHaveScreenshot('bankabruf-karte.png');
  });

  test('bankzugang-panel', async ({ page }) => {
    await oeffneKontoPanel(page, /^Gemeinschaftskonto/);
    await page.mouse.move(700, 5);
    await expect(page.locator('[data-bankzugang]')).toHaveScreenshot('bankzugang-panel.png');
  });

  test('bankabruf-pin', async ({ page }) => {
    await oeffneKontoPanel(page, /^Gemeinschaftskonto/);
    await produktnummerEintragen(page);
    await zumEingang(page);
    await page.getByRole('button', { name: 'Umsätze abrufen' }).click();
    const dialog = page.getByRole('dialog', { name: 'PIN für Musterbank' });
    await expect(dialog).toBeVisible();
    await page.mouse.move(700, 5);
    await expect(dialog).toHaveScreenshot('bankabruf-pin.png');
  });
});

test('ohne Produktnummer: ehrlicher Hinweis und Sprung zum Bankzugang', async ({ page }) => {
  await oeffneEingang(page);
  const karte = page.locator('[data-bankabruf]');
  await expect(karte.locator('[data-hinweis="produktnummer"]')).toContainText('Deutschen Kreditwirtschaft');
  await expect(karte.getByRole('button', { name: 'Umsätze abrufen' })).toHaveCount(0);
  // Der letzte Abruf und der Vergleich mit der Bank stehen trotzdem da.
  const gem = karte.locator('[data-abruf-konto="1"]');
  await expect(gem).toContainText('Zuletzt abgerufen am 28.11.2026');
  await expect(gem).toContainText('Bank meldet am 27.11.2026 2.243,29 €, im Haushaltsbuch 2.243,29 €. stimmt überein');

  await karte.getByRole('button', { name: 'Produktnummer eintragen →' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Konten und Banken' })).toBeVisible();
  const panel = page.locator('[data-bankzugang="1"]');
  await expect(panel).toBeVisible();
  const nummer = panel.getByLabel('FinTS-Produktnummer (für alle Konten)');
  await expect(nummer).toHaveAttribute('type', 'password');
  await produktnummerEintragen(page);

  await zumEingang(page);
  await expect(page.locator('[data-hinweis="produktnummer"]')).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Umsätze abrufen' })).toBeEnabled();
});

test('Abruf: PIN mittig, Esc bricht ab, falsche PIN, Freigabe in der App, Ergebnis als Satz', async ({ page }) => {
  await oeffneKontoPanel(page, /^Gemeinschaftskonto/);
  await produktnummerEintragen(page);
  await zumEingang(page);

  // Esc bricht ab.
  await page.getByRole('button', { name: 'Umsätze abrufen' }).click();
  const pin = page.getByRole('dialog', { name: 'PIN für Musterbank' });
  await expect(pin).toBeVisible();
  const feld = pin.getByLabel('PIN fürs Online-Banking');
  await expect(feld).toBeFocused();
  await expect(feld).toHaveAttribute('type', 'password');
  await expect(feld).toHaveAttribute('autocomplete', 'off');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.locator('[data-bankabruf]')).toContainText('Abruf abgebrochen.');

  // Falsche PIN: verständlicher Satz, das Feld ist leer und hat wieder den Fokus.
  await page.getByRole('button', { name: 'Umsätze abrufen' }).click();
  await feld.fill('00000');
  await page.keyboard.press('Enter');
  await expect(pin.getByRole('alert')).toContainText('PIN oder Benutzerkennung stimmt nicht');
  await expect(feld).toHaveValue('');
  await expect(feld).toBeFocused();

  // Richtige PIN: Freigabe in der App, erst wartend, dann frei.
  await feld.fill('12345');
  await pin.getByRole('button', { name: 'Abrufen' }).click();
  const freigabe = page.getByRole('dialog', { name: 'Freigabe für Musterbank' });
  await expect(freigabe).toContainText('Bitte den Abruf in der App der Bank freigeben (App-Freigabe).');
  await expect(freigabe.getByText('Wartet auf die Freigabe in der App …')).toBeVisible();
  await expect(freigabe.getByRole('textbox')).toHaveCount(0);

  // Danach die zweite Anmeldung (Girokonto Tom): noch nicht geprüft.
  const zweite = page.getByRole('dialog', { name: 'PIN für DKB' });
  await expect(zweite).toBeVisible();
  await zweite.getByLabel('PIN fürs Online-Banking').fill('12345');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('dialog')).toHaveCount(0);

  const ergebnis = page.locator('[data-abruf-ergebnis]');
  await expect(ergebnis.first()).toHaveText(
    'Gemeinschaftskonto: 0 neue Umsätze, 8 schon vorhanden. Bank meldet am 30.11.2026 2.184,37 €, im Haushaltsbuch 2.184,37 €.',
  );
  await expect(ergebnis.nth(1)).toHaveText('Bitte im Bankzugang zuerst „Verbindung prüfen“.');
  const gem = page.locator('[data-abruf-konto="1"]');
  await expect(gem).toContainText('Zuletzt abgerufen am 30.11.2026');
  await expect(gem).toContainText('Bank meldet am 30.11.2026 2.184,37 €, im Haushaltsbuch 2.184,37 €.');
  // Der Eingang zeigt nur fertige Sätze, keine Kennzahlen.
  await expect(page.locator('[data-kennzahl]')).toHaveCount(0);
});

test('TAN-Eingabe von Hand: Feld mit Fokus, falsche TAN als Satz', async ({ page }) => {
  await oeffneKontoPanel(page, /^Gemeinschaftskonto/);
  await produktnummerEintragen(page);
  const panel = page.locator('[data-bankzugang="1"]');
  await panel.getByRole('button', { name: 'Ändern', exact: true }).last().click();
  await panel.getByLabel('TAN-Verfahren').selectOption({ label: 'SMS-TAN' });
  await panel.getByRole('button', { name: 'Bankzugang speichern' }).click();
  await expect(panel.locator('[data-meldung="gut"]')).toContainText('Bankzugang für „Gemeinschaftskonto“ gespeichert.');
  await expect(panel).toContainText('SMS-TAN');

  await zumEingang(page);
  await page.getByRole('button', { name: 'Umsätze abrufen' }).click();
  await page.getByRole('dialog', { name: 'PIN für Musterbank' }).getByLabel('PIN fürs Online-Banking').fill('12345');
  await page.keyboard.press('Enter');
  const tan = page.getByRole('dialog', { name: 'TAN für Musterbank' });
  await expect(tan).toContainText('Auftrag: Umsätze abrufen');
  const feld = tan.getByLabel('TAN');
  await expect(feld).toBeFocused();
  await expect(feld).toHaveAttribute('autocomplete', 'off');
  await feld.fill('000000');
  await tan.getByRole('button', { name: 'TAN senden' }).click();
  await expect(page.getByRole('dialog').getByRole('alert')).toContainText('Die TAN stimmt nicht');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('Bankzugang: Prüfungen, Verbindung prüfen holt Verfahren und Konten der Bank', async ({ page }) => {
  await oeffneKontoPanel(page, /^Girokonto Tom/);
  await produktnummerEintragen(page);
  const panel = page.locator('[data-bankzugang="2"]');
  await expect(panel).toContainText('Noch nicht geprüft');
  await expect(panel).toContainText('Zahlungen löst es nie aus');

  // Falsche Eingaben → Satz aus dem Kern (hier nachgespielt).
  await panel.getByRole('button', { name: 'Ändern', exact: true }).last().click();
  await panel.getByLabel('Bankleitzahl').fill('1234');
  await panel.getByRole('button', { name: 'Bankzugang speichern' }).click();
  await expect(panel.locator('[data-meldung="fehler"]')).toHaveText('Die Bankleitzahl hat 8 Ziffern.');
  await panel.getByLabel('Bankleitzahl').fill('09876543');
  await panel.getByLabel('FinTS-Adresse der Bank').fill('http://fints.example.invalid/direktbank');
  await panel.getByRole('button', { name: 'Bankzugang speichern' }).click();
  await expect(panel.locator('[data-meldung="fehler"]')).toContainText('https://');
  await panel.getByLabel('FinTS-Adresse der Bank').fill('https://fints.example.invalid/direktbank');
  await panel.getByRole('button', { name: 'Bankzugang speichern' }).click();
  await expect(panel.locator('[data-meldung="gut"]')).toBeVisible();

  await panel.getByRole('button', { name: 'Verbindung prüfen' }).click();
  const dialog = page.getByRole('dialog', { name: 'Verbindung prüfen' });
  await dialog.getByLabel('PIN fürs Online-Banking').fill('12345');
  await dialog.getByRole('button', { name: 'Prüfen' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(panel.locator('[data-meldung="gut"]')).toHaveText(
    'Verbindung steht: Direktbank, 1 Konto bei der Bank. TAN-Verfahren: „SMS-TAN“ und „App-Freigabe“.',
  );
  // Zwei Verfahren: Der Mensch wählt; das Formular steht dafür offen.
  const verfahren = panel.getByLabel('TAN-Verfahren');
  await expect(verfahren.locator('option')).toHaveText(['bitte wählen', 'SMS-TAN', 'App-Freigabe']);
  await expect(panel.getByLabel('Konto bei der Bank').locator('option')).toHaveText([
    'IBAN dieses Kontos',
    'DE00 1203 0000 0000 2222 02 · Girokonto',
  ]);
});

test('Karte und Panel laufen bei 900 px nicht über', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 800 });
  await oeffneEingang(page);
  let masse = await page.evaluate(() => [document.documentElement.scrollWidth, document.documentElement.clientWidth]);
  expect(masse[0]).toBeLessThanOrEqual(masse[1] ?? 0);
  await oeffneKontoPanel(page, /^Gemeinschaftskonto/);
  masse = await page.evaluate(() => [document.documentElement.scrollWidth, document.documentElement.clientWidth]);
  expect(masse[0]).toBeLessThanOrEqual(masse[1] ?? 0);
});
