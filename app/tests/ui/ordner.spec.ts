import { expect, test, type Page } from '@playwright/test';
import { oeffneSeite, unterseite } from './hilfen';

// U3 · Beobachteter Ordner. Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json).
// Im Browser wird nie ein Ordner gelesen: Das Beobachten wird nur nachgespielt.
//
// Die Teile stehen unter System › Anbindungen (Abschnitt „Ordner“, ordner/OrdnerEinstellungen.tsx) und
// in seiten/Eingang.tsx (Zeile unter Paperless). Die alte Adresse …&reiter=ordner führt dorthin.

const BEISPIEL_ORDNER = 'C:\\Users\\Lena\\OneDrive\\Bilder\\Eigene Aufnahmen';

/** Öffnet System › Anbindungen mit offenem Abschnitt Ordner (alte Adresse). `angaben` z. B. `&ordner=ein`. */
async function oeffneOrdner(page: Page, angaben = '') {
  await oeffneSeite(page, `ki&reiter=ordner${angaben}`);
  await expect(page.getByRole('heading', { level: 1, name: 'Anbindungen' })).toBeVisible();
  if ((page.viewportSize()?.width ?? 0) >= 1000) {
    await expect(unterseite(page, 'Anbindungen')).toHaveAttribute('aria-current', 'page');
  }
  await expect(page.locator('[data-anbindung="ordner"] > .abschnitt__kopf > .abschnitt__knopf')).toHaveAttribute(
    'aria-expanded',
    'true',
  );
  await page.locator('[data-ordner-zustand]').waitFor();
  await page.locator('[data-ordner-stand]').waitFor();
}

/** Öffnet den Dialog hinter einem Knopf im Abschnitt Ordner. */
async function dialogOeffnen(page: Page, knopf: string | RegExp) {
  await page.locator('[data-anbindung="ordner"]').getByRole('button', { name: knopf }).click();
  const dialog = page.locator('dialog[open]');
  await dialog.waitFor();
  return dialog;
}

/** Öffnet den Eingang mit der Zeile „Ordner“. */
async function oeffneEingang(page: Page, angaben = '&ordner=ein') {
  await oeffneSeite(page, `eingang${angaben}`);
  const dokumente = page.locator('section[aria-label="Dokumente"]');
  await dokumente.waitFor();
  await quellenOeffnen(page);
  if (angaben.includes('ordner=ein')) await page.locator('[data-ordner-zeile]').waitFor();
}

/** V3: Bankabruf, Paperless und Ordner stehen im Eingang im Abschnitt „Quellen“ – aufklappen. */
async function quellenOeffnen(page: Page) {
  const knopf = page.locator('[data-quellen] .abschnitt__knopf');
  await knopf.waitFor();
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
}

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

test.describe('Bildvergleich Beobachteter Ordner', () => {
  test('ordner-einstellungen', async ({ page }) => {
    await oeffneOrdner(page, '&ordner=ein');
    await expect(page.locator('[data-ordner-zustand]')).toHaveText('beobachtet');
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('ordner-einstellungen.png', { fullPage: true });
  });

  test('ordner-einstellungen-dunkel-900px', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.setViewportSize({ width: 900, height: 900 });
    await oeffneOrdner(page, '&ordner=ein');
    await ohneUeberlauf(page, 'Reiter Ordner bei 900 px');
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('ordner-einstellungen-dunkel-900px.png', { fullPage: true });
  });

  test('eingang-ordner', async ({ page }) => {
    await oeffneEingang(page);
    const zeile = page.locator('[data-ordner-zeile]');
    await expect(zeile).toContainText('beobachtet');
    await page.mouse.move(700, 895);
    await expect(zeile).toHaveScreenshot('eingang-ordner.png');
  });

  test('eingang-ordner-dunkel-schmal', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.setViewportSize({ width: 640, height: 900 });
    await oeffneEingang(page);
    await ohneUeberlauf(page, 'Eingang mit Ordner-Zeile bei 640 px');
    await expect(page.locator('[data-ordner-zeile]')).toHaveScreenshot('eingang-ordner-dunkel-schmal.png');
  });
});

test.describe('Beobachteter Ordner', () => {
  test('Standard ist aus; einschalten, Ordner wählen, Stand lesen', async ({ page }) => {
    await oeffneOrdner(page);
    const zustand = page.locator('[data-ordner-zustand]');
    await expect(zustand).toHaveText('aus');
    await expect(page.getByLabel('Neue Dateien aus dem Ordner übernehmen')).toHaveValue('nein');
    await expect(page.locator('[data-ordner-pfad]')).toHaveText('Noch kein Ordner gewählt');
    const abstand = await dialogOeffnen(page, /^Ändern Abstand/);
    await expect(abstand.getByLabel('Nachsehen alle (Minuten)')).toHaveValue('5');
    await expect(abstand.getByLabel('Melden nach (Tagen)')).toHaveValue('3');
    await page.keyboard.press('Escape');
    await expect(page.getByLabel('Unterordner mitnehmen')).toHaveValue('nein');
    await expect(page.getByRole('button', { name: 'Jetzt nachsehen' })).toBeDisabled();
    await expect(page.getByRole('button', { name: 'Auch vorhandene übernehmen' })).toBeDisabled();
    await expect(page.getByText('Das Programm liest dort nur')).toBeVisible();

    // Eingeschaltet, aber noch kein Ordner: ehrlich „Ordner fehlt“.
    await page.getByLabel('Neue Dateien aus dem Ordner übernehmen').selectOption('ja');
    await expect(zustand).toHaveText('Ordner fehlt');
    await expect(page.locator('[data-ordner-stand]')).toHaveText('Es ist noch kein Ordner gewählt.');
    await expect(page.getByRole('button', { name: 'Jetzt nachsehen' })).toBeDisabled();

    // „Ordner wählen“ (in der Vorschau nachgespielt) trägt den Ordner ein.
    await page.getByRole('button', { name: 'Ordner wählen' }).click();
    await expect(page.locator('[data-ordner-pfad]')).toHaveText(BEISPIEL_ORDNER);
    await expect(zustand).toHaveText('beobachtet');
    await expect(page.locator('[data-ordner-stand]')).toContainText('Zuletzt nachgesehen am 30.11.2026');
    await expect(page.locator('[data-ordner-seit]')).toContainText('Älteres bleibt unberührt liegen.');
    const letzte = page.getByRole('region', { name: 'Zuletzt gelesen' });
    await letzte.locator('.abschnitt__knopf').click();
    await expect(letzte).toContainText('Zählerstand Strom.jpg');

    // „Jetzt nachsehen“ liest in der Vorschau nichts – und sagt das.
    await page.getByRole('button', { name: 'Jetzt nachsehen' }).click();
    await expect(page.locator('[data-ordner-meldung]')).toContainText('Vorschau');
  });

  test('Ordner von Hand eintragen: nur volle Pfade', async ({ page }) => {
    await oeffneOrdner(page);
    const dialog = await dialogOeffnen(page, 'Pfad eintragen');
    const feld = dialog.getByLabel('Ordner', { exact: true });
    const speichern = dialog.getByRole('button', { name: 'Speichern' });
    await expect(speichern).toBeDisabled();
    await feld.fill('Bilder');
    await speichern.click();
    await expect(dialog.getByRole('alert')).toContainText('vollen Pfad');
    await feld.fill('\\\\NAS\\Scans');
    await speichern.click();
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    await expect(page.getByRole('alert')).toHaveCount(0);
    await expect(page.locator('[data-ordner-pfad]')).toHaveText('\\\\NAS\\Scans');
  });

  test('Abstand, Erinnerung, Unterordner und Art lassen sich einstellen', async ({ page }) => {
    await oeffneOrdner(page, '&ordner=ein');
    const dialog = await dialogOeffnen(page, /^Ändern Abstand/);
    const abstand = dialog.getByLabel('Nachsehen alle (Minuten)');
    const speichern = dialog.getByRole('button', { name: 'Speichern' });
    await abstand.fill('0');
    await speichern.click();
    await expect(dialog.getByRole('alert')).toContainText('ganze Zahl von 1 bis 1440');
    await abstand.fill('30');
    await dialog.getByLabel('Melden nach (Tagen)').fill('7');
    await speichern.click();
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    await expect(page.getByRole('alert')).toHaveCount(0);
    await expect(page.locator('[data-anbindung="ordner"]')).toContainText('Nachsehen alle (Minuten): 30');
    await expect(page.locator('[data-anbindung="ordner"]')).toContainText('Melden nach (Tagen): 7');
    await page.getByLabel('Unterordner mitnehmen').selectOption('ja');
    await expect(page.getByLabel('Unterordner mitnehmen')).toHaveValue('ja');
    await page.getByLabel('Art für alle Dateien aus dem Ordner').selectOption({ label: 'Kassenbon' });
    await expect(page.getByLabel('Art für alle Dateien aus dem Ordner')).toHaveValue('kassenbon');
  });

  test('„Auch vorhandene übernehmen“ fragt erst in der Mitte nach', async ({ page }) => {
    await oeffneOrdner(page, '&ordner=ein');
    await page.getByRole('button', { name: 'Auch vorhandene übernehmen' }).click();
    const frage = page.getByRole('dialog');
    await expect(frage).toContainText('Im Ordner selbst ändert sich nichts.');
    await frage.getByRole('button', { name: 'Abbrechen' }).click();
    await expect(frage).toHaveCount(0);
    await expect(page.locator('[data-ordner-meldung]')).toHaveCount(0);
    await page.getByRole('button', { name: 'Auch vorhandene übernehmen' }).click();
    await page.getByRole('dialog').getByRole('button', { name: 'Vorhandene übernehmen' }).click();
    await expect(page.locator('[data-ordner-meldung]')).toContainText('Vorschau');
  });

  test('Nur zum Ansehen geöffnet: nichts lässt sich ändern', async ({ page }) => {
    await oeffneOrdner(page, '&ordner=ein&nurlesen=1');
    await expect(page.getByLabel('Neue Dateien aus dem Ordner übernehmen')).toBeDisabled();
    await expect(page.getByRole('button', { name: 'Pfad eintragen' })).toBeDisabled();
    await expect(page.getByRole('button', { name: 'Ordner wählen' })).toBeDisabled();
    await expect(page.getByRole('button', { name: 'Jetzt nachsehen' })).toBeDisabled();
    await expect(page.getByRole('button', { name: 'Auch vorhandene übernehmen' })).toBeDisabled();
  });

  test('Tastatur: Ordner wählen und nachsehen ohne Maus', async ({ page }) => {
    await oeffneOrdner(page);
    await page.getByLabel('Neue Dateien aus dem Ordner übernehmen').focus();
    await page.keyboard.press('ArrowDown');
    await expect(page.locator('[data-ordner-zustand]')).toHaveText('Ordner fehlt');
    await page.getByRole('button', { name: 'Ordner wählen' }).focus();
    await page.keyboard.press('Enter');
    await expect(page.locator('[data-ordner-zustand]')).toHaveText('beobachtet');
    await page.getByRole('button', { name: 'Jetzt nachsehen' }).focus();
    await page.keyboard.press('Enter');
    await expect(page.locator('[data-ordner-meldung]')).toBeVisible();
  });

  test('Zeile im Eingang: nur wenn eingeschaltet, mit Stand und „Jetzt nachsehen“', async ({ page }) => {
    // Im Beispielhaushalt ist das Beobachten aus: keine Zeile.
    await oeffneEingang(page, '');
    await expect(page.locator('[data-ordner-zeile]')).toHaveCount(0);

    await oeffneEingang(page);
    const zeile = page.locator('[data-ordner-zeile]');
    await expect(zeile).toContainText('beobachtet');
    await expect(zeile).toContainText('Zuletzt nachgesehen am 30.11.2026');
    await expect(zeile).toContainText('5 Dateien übernommen.');
    await zeile.getByRole('button', { name: 'Jetzt nachsehen' }).click();
    await expect(zeile.getByRole('status')).toContainText('Vorschau');
    // Kein Textlink: Der Weg zu den Einstellungen ist ein Knopf mit „→“.
    await expect(zeile.locator('a')).toHaveCount(0);
    await expect(zeile.getByRole('button', { name: 'Einstellungen →' })).toBeVisible();
  });
});
