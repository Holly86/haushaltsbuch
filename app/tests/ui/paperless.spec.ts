import { expect, test, type Page } from '@playwright/test';
import { oeffne, oeffneSeite } from './hilfen';

// S4 · Paperless-ngx. Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json).
// Im Browser geht nie etwas ins Netz: Paperless wird nur nachgespielt.

const AUSGEDACHT = 'ausgedachtes-kennzeichen-nur-fuer-den-test';

/** V3: Paperless und Ordner stehen im Eingang im Abschnitt „Quellen“ – aufklappen. */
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

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

test.describe('Bildvergleich Paperless', () => {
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
