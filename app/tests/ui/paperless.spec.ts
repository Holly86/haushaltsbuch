import { expect, test, type Page } from '@playwright/test';
import { oeffne, oeffneSeite } from './hilfen';

// S4 · Paperless-ngx und PSD2. Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json).
// Im Browser geht nie etwas ins Netz: Paperless und der PSD2-Dienst werden nur nachgespielt.

const AUSGEDACHT = 'ausgedachtes-kennzeichen-nur-fuer-den-test';

/** V3: Bankabruf, Paperless und Ordner stehen im Eingang im Abschnitt „Quellen“ – aufklappen. */
async function quellenOeffnen(page: Page) {
  const knopf = page.locator('[data-quellen] .abschnitt__knopf');
  await knopf.waitFor();
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
}

/** System › Anbindungen mit offenem Abschnitt Paperless (alte Adresse …&reiter=paperless). */
async function oeffnePaperless(page: Page) {
  await oeffneSeite(page, 'ki&reiter=paperless');
  await page.locator('[data-paperless-zustand]').waitFor();
  await page.locator('[data-paperless-stand]').waitFor();
}

/** Öffnet den Dialog hinter einem Knopf im Abschnitt Paperless. */
async function dialogOeffnen(page: Page, knopf: RegExp) {
  await page.locator('[data-anbindung="paperless"]').getByRole('button', { name: knopf }).click();
  const dialog = page.locator('dialog[open]');
  await dialog.waitFor();
  return dialog;
}

async function einschalten(page: Page) {
  await page.getByLabel('Dokumente aus Paperless abholen').selectOption('ja');
  await expect(page.locator('[data-paperless-zustand]')).toHaveText('verbunden');
}

async function oeffneKonto(page: Page, name: string) {
  await oeffne(page, 'zustand=offen&seite=einstellungen&reiter=konten-und-banken');
  await kontoWaehlen(page, name);
}

/**
 * Öffnet ein Konto. R1: Der PSD2-Abschnitt steht nur da, wenn im Konto der Zugang „PSD2-Dienst“
 * gewählt ist (oder PSD2 schon an ist); sonst wird er im Formular gewählt.
 */
async function kontoWaehlen(page: Page, name: string) {
  await page.locator('[data-konto-verwaltung]').filter({ hasText: name }).first().click();
  const panel = page.locator('[data-seitenpanel]');
  await panel.waitFor();
  if ((await panel.getByLabel('Zugang').inputValue()) !== 'psd2') {
    await expect(panel.locator('[data-psd2]')).toHaveCount(0);
    await panel.getByLabel('Zugang').selectOption('psd2');
  }
  await page.locator('[data-psd2]').waitFor();
}

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

/** Geht im Abschnitt PSD2 bis „verbunden“ (alles nur nachgespielt). */
async function psd2Verbinden(page: Page) {
  const psd2 = page.locator('[data-psd2]');
  await psd2.getByLabel('Umsätze für dieses Konto über einen PSD2-Dienst abrufen').click(); // gesetzt wird erst nach der Antwort des Kerns – darum click statt check
  await expect(psd2).toHaveAttribute('data-psd2', 'dienst_fehlt');
  await psd2.getByLabel('Kennung der Anwendung').fill(AUSGEDACHT);
  await psd2.getByRole('button', { name: 'Eintragen' }).first().click();
  await expect(psd2.locator('[data-psd2-anwendung]')).toHaveText('eingetragen');
  await psd2.getByLabel('Privater Schlüssel der Anwendung').fill(AUSGEDACHT);
  await psd2.getByRole('button', { name: 'Eintragen' }).nth(1).click();
  await expect(psd2.locator('[data-psd2-schluessel]')).toHaveText('eingetragen');
  await psd2.getByLabel('Rückkehr-Adresse').fill('https://localhost/haushaltsbuch');
  await psd2.getByRole('button', { name: 'Angaben speichern' }).click();
  await expect(psd2).toHaveAttribute('data-psd2', 'bank_fehlt');
  await psd2.getByLabel('Bank beim Dienst').fill('Beispielbank');
  await psd2.getByRole('button', { name: 'Bank speichern' }).click();
  await expect(psd2).toHaveAttribute('data-psd2', 'zustimmung_fehlt');
  await psd2.getByRole('button', { name: 'Zustimmung bei der Bank beginnen' }).click();
  await expect(psd2).toHaveAttribute('data-psd2', 'wartet_auf_code');
  await expect(psd2.locator('[data-psd2-adresse]')).toContainText('https://bank.beispiel.example/');
  await psd2
    .getByLabel('Adresse nach der Zustimmung')
    .fill('https://localhost/haushaltsbuch?code=erfunden&state=vorschau');
  await psd2.getByRole('button', { name: 'Eintragen' }).click();
  await expect(psd2).toHaveAttribute('data-psd2', 'verbunden');
}

test.describe('Bildvergleich Paperless und PSD2', () => {
  test('paperless-reiter', async ({ page }) => {
    await oeffnePaperless(page);
    await einschalten(page);
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('paperless-reiter.png', { fullPage: true });
  });

  test('paperless-reiter-dunkel-900px', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.setViewportSize({ width: 900, height: 900 });
    await oeffnePaperless(page);
    await einschalten(page);
    await ohneUeberlauf(page, 'Reiter Paperless bei 900 px');
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('paperless-reiter-dunkel-900px.png', { fullPage: true });
  });

  test('eingang-paperless', async ({ page }) => {
    await oeffnePaperless(page);
    await einschalten(page);
    // Ohne neu zu laden in den Eingang wechseln: Die Vorschau merkt sich „eingeschaltet“.
    await page.getByRole('navigation').getByRole('button', { name: /Eingang/ }).click();
    await quellenOeffnen(page);
    await page.locator('[data-paperless-zeile]').waitFor();
    await page.locator('.dokumente').waitFor();
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('eingang-paperless.png');
  });

  test('konto-psd2', async ({ page }) => {
    await oeffneKonto(page, 'Tagesgeld');
    await psd2Verbinden(page);
    await page.mouse.move(400, 895);
    await expect(page.locator('[data-seitenpanel]')).toHaveScreenshot('konto-psd2.png');
  });

  test('konto-psd2-aus', async ({ page }) => {
    await oeffneKonto(page, 'Tagesgeld');
    await page.mouse.move(400, 895);
    await expect(page.locator('[data-psd2]')).toHaveScreenshot('konto-psd2-aus.png');
  });
});

test('Paperless: Standard ist aus, im Eingang steht dann keine Zeile', async ({ page }) => {
  await oeffnePaperless(page);
  await expect(page.locator('[data-paperless-zustand]')).toHaveText('aus');
  await expect(page.getByLabel('Dokumente aus Paperless abholen')).toHaveValue('nein');
  await expect(page.locator('[data-paperless-stand]')).toContainText('ausgeschaltet');
  await expect(page.getByRole('button', { name: 'Jetzt nachsehen' })).toBeDisabled();
  await expect(page.getByRole('heading', { level: 1, name: 'Anbindungen' })).toBeVisible();
  await expect(page.locator('[data-anbindung="paperless"]')).toContainText('Nachsehen alle (Minuten): 15');
  await expect(page.locator('[data-anbindung="paperless"]')).toContainText('Melden nach (Tagen): 3');
  const abstand = await dialogOeffnen(page, /^Ändern Abstand/);
  await expect(abstand.getByLabel('Nachsehen alle (Minuten)')).toHaveValue('15');
  await expect(abstand.getByLabel('Melden nach (Tagen)')).toHaveValue('3');
  await page.keyboard.press('Escape');
  // Der Hinweis auf den nur lesenden Zugang steht immer da; der zum Token beim Eintragen.
  await expect(page.getByText('Es ändert, verschiebt und löscht in Paperless nie etwas.')).toBeVisible();
  const token = await dialogOeffnen(page, /^(Eintragen|Ändern) Zugang/);
  await expect(token.getByText('der Dokumente nur ansehen darf')).toBeVisible();
  await page.keyboard.press('Escape');

  await page
    .getByRole('navigation')
    .getByRole('button', { name: /Eingang/ })
    .click();
  await page.locator('.dokumente').waitFor();
  await expect(page.locator('[data-paperless-zeile]')).toHaveCount(0);
});

test('Paperless: einschalten, Stand, Token bleibt verborgen, Zeile im Eingang', async ({ page }) => {
  await oeffnePaperless(page);
  await einschalten(page);
  await expect(page.locator('[data-paperless-stand]')).toContainText('Zuletzt erreicht am 30.11.2026');
  await expect(page.locator('[data-paperless-stand]')).toContainText('Nächster Versuch');
  await expect(page.getByText('Älteres bleibt dort.')).toBeVisible();

  // Token eintragen (Dialog, Feld verdeckt): Danach steht nur „eingetragen“ da.
  let dialog = await dialogOeffnen(page, /^(Eintragen|Ändern) Zugang/);
  await expect(dialog.getByLabel('Zugang (Token)')).toHaveAttribute('type', 'password');
  await dialog.getByLabel('Zugang (Token)').fill(AUSGEDACHT);
  await dialog.getByRole('button', { name: 'Eintragen' }).click();
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  await expect(page.locator('[data-paperless-token]')).toHaveText('eingetragen');
  await expect(page.locator('body')).not.toContainText(AUSGEDACHT);

  // Adresse: Unbrauchbares wird als Satz abgelehnt (im Dialog).
  dialog = await dialogOeffnen(page, /^Ändern Adresse/);
  await dialog.getByLabel('Adresse von Paperless').fill('paperless im keller');
  await dialog.getByRole('button', { name: 'Speichern' }).click();
  await expect(dialog.getByRole('alert')).toContainText('Die Adresse muss mit https:// oder http:// beginnen');
  await page.keyboard.press('Escape');

  // Abstand: nur ganze Zahlen im erlaubten Bereich.
  dialog = await dialogOeffnen(page, /^Ändern Abstand/);
  await dialog.getByLabel('Nachsehen alle (Minuten)').fill('0');
  await dialog.getByRole('button', { name: 'Speichern' }).click();
  await expect(dialog.getByRole('alert')).toContainText('Bitte eine ganze Zahl von 1 bis 1440');
  await dialog.getByLabel('Nachsehen alle (Minuten)').fill('30');
  await dialog.getByRole('button', { name: 'Speichern' }).click();
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  await expect(page.getByRole('alert')).toHaveCount(0);
  await expect(page.locator('[data-anbindung="paperless"]')).toContainText('Nachsehen alle (Minuten): 30');

  // Dokumenttyp zuordnen (Unterabschnitt „Dokumenttypen“).
  await page.getByRole('region', { name: 'Dokumenttypen' }).locator('.abschnitt__knopf').click();
  const brief = page.getByLabel('Art für Brief');
  await expect(brief).toHaveValue('');
  await brief.selectOption('sonstiges');
  await expect(brief).toHaveValue('sonstiges');
  await expect(page.getByLabel('Art für Spendenquittung')).toHaveValue('steuer');

  // Probe und „Jetzt nachsehen“ sprechen im Browser mit niemandem – und sagen das.
  await page.getByRole('button', { name: 'Verbindung prüfen' }).click();
  await expect(page.locator('[data-paperless-meldung]')).toContainText('Vorschau');

  // Im Eingang steht jetzt die Zeile, mit demselben Stand.
  await page.getByRole('navigation').getByRole('button', { name: /Eingang/ }).click();
  await quellenOeffnen(page);
  const zeile = page.locator('[data-paperless-zeile]');
  await expect(zeile).toContainText('verbunden');
  await expect(zeile).toContainText('Zuletzt erreicht am 30.11.2026');
  await expect(zeile).toContainText('4 Dokumente abgeholt.');
  await zeile.getByRole('button', { name: 'Jetzt nachsehen' }).click();
  await expect(zeile.getByRole('status')).toContainText('Vorschau');
});

test('Paperless: nur zum Ansehen geöffnet lässt sich nichts ändern', async ({ page }) => {
  await oeffne(page, 'zustand=offen&nurlesen=1&seite=ki&reiter=paperless');
  await page.locator('[data-paperless-zustand]').waitFor();
  await expect(page.getByLabel('Dokumente aus Paperless abholen')).toBeDisabled();
  await expect(page.getByRole('button', { name: /^Ändern Adresse/ })).toBeDisabled();
  await expect(page.getByRole('button', { name: /^(Eintragen|Ändern) Zugang/ })).toBeDisabled();
});

test('PSD2: Standard ist aus, mit Erklärung zum fremden Dienst', async ({ page }) => {
  await oeffneKonto(page, 'Girokonto Tom');
  const psd2 = page.locator('[data-psd2]');
  await expect(psd2).toHaveAttribute('data-psd2', 'aus');
  await expect(psd2.locator('[data-psd2-zustand]')).toHaveText('aus');
  await expect(psd2.getByLabel('Umsätze für dieses Konto über einen PSD2-Dienst abrufen')).not.toBeChecked();
  await expect(psd2).toContainText('Dafür ist ein fremder Dienst nötig (Enable Banking)');
  await expect(psd2).toContainText('Zahlungen löst es nie aus');
  // Ausgeschaltet gibt es nichts einzutragen und nichts abzurufen (nur den Knopf zum Zuklappen).
  await expect(psd2.locator('.abschnitt__inhalt').getByRole('button')).toHaveCount(0);
});

test('PSD2: Schritt für Schritt bis zum Abruf, Kennung und Schlüssel bleiben verborgen', async ({ page }) => {
  await oeffneKonto(page, 'Tagesgeld');
  await psd2Verbinden(page);
  const psd2 = page.locator('[data-psd2]');
  await expect(psd2.locator('[data-psd2-zustand]')).toHaveText('verbunden');
  await expect(psd2.locator('[data-psd2-gueltig]')).toHaveText('Zustimmung gültig bis 28.02.2027 (noch 90 Tage).');
  await expect(page.locator('body')).not.toContainText(AUSGEDACHT);
  // T4: Abgerufen wird nur noch an einem Ort – in der Karte „Umsätze abrufen“ im Eingang
  // (geprüft in kurse.spec.ts). Im Konto steht die Einrichtung und der Sprung dorthin.
  await expect(psd2.getByRole('button', { name: 'Jetzt abrufen' })).toHaveCount(0);
  await expect(psd2.locator('[data-psd2-abruf-ort]')).toContainText('Abgerufen wird im Eingang');
  await expect(psd2.getByRole('button', { name: 'Zum Abruf im Eingang →' })).toBeVisible();

  // Die Angaben zur Anwendung gelten für alle Konten: Ein zweites Konto fragt nur noch nach der Bank.
  await page.keyboard.press('Escape');
  await kontoWaehlen(page, 'Girokonto Lena');
  const zweites = page.locator('[data-psd2]');
  await expect(zweites).toHaveAttribute('data-psd2', 'aus');
  await zweites.getByLabel('Umsätze für dieses Konto über einen PSD2-Dienst abrufen').click(); // gesetzt wird erst nach der Antwort des Kerns – darum click statt check
  await expect(zweites).toHaveAttribute('data-psd2', 'bank_fehlt');

  // Ausschalten: zurück auf „aus“.
  await zweites.getByLabel('Umsätze für dieses Konto über einen PSD2-Dienst abrufen').click();
  await expect(zweites).toHaveAttribute('data-psd2', 'aus');
});

test('PSD2: schmales Fenster und dunkel ohne seitliches Überlaufen', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.setViewportSize({ width: 900, height: 900 });
  await oeffneKonto(page, 'Tagesgeld');
  await psd2Verbinden(page);
  await ohneUeberlauf(page, 'Konto-Panel mit PSD2 bei 900 px');
});
