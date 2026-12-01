import { expect, test, type Page } from '@playwright/test';
import { oeffneSeite } from './hilfen';

// U3 · Beobachteter Ordner. Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json).
// Im Browser wird nie ein Ordner gelesen: Das Beobachten wird nur nachgespielt.
//
// Einbindung: Die Teile gehören in seiten/Ki.tsx (Reiter „Ordner“) und seiten/Eingang.tsx (Zeile
// unter Paperless). Solange das noch nicht geschehen ist, hängt der Test sie über
// ordner-probe.tsx selbst an dieselbe Stelle; ist es geschehen, benutzt er sie dort.

const BEISPIEL_ORDNER = 'C:\\Users\\Lena\\OneDrive\\Bilder\\Eigene Aufnahmen';

async function probeLaden(page: Page) {
  await page.addScriptTag({ type: 'module', url: '/tests/ui/ordner-probe.tsx' });
  await page.waitForFunction(() => typeof window.ordnerProbe === 'function');
}

/** Öffnet KI und Automatik › Ordner. `angaben` z. B. `&ordner=ein`. */
async function oeffneOrdner(page: Page, angaben = '') {
  await oeffneSeite(page, `ki&reiter=ordner${angaben}`);
  const reiter = page.getByRole('tab', { name: 'Ordner', exact: true });
  await page.locator('.ki-reiter').waitFor();
  if ((await reiter.count()) === 0) {
    await probeLaden(page);
    await page.evaluate(() => {
      const leiste = document.querySelector('.ki-reiter');
      if (!leiste?.parentElement) throw new Error('Reiterleiste fehlt');
      // Der Inhalt des gezeigten Reiters weicht dem Teil „Ordner“.
      let danach = leiste.nextElementSibling as HTMLElement | null;
      while (danach) {
        danach.style.display = 'none';
        danach = danach.nextElementSibling as HTMLElement | null;
      }
      const platz = document.createElement('div');
      leiste.parentElement.append(platz);
      window.ordnerProbe?.('einstellungen', platz);
    });
  }
  await page.locator('[data-ordner-zustand]').waitFor();
}

/** Öffnet den Eingang mit der Zeile „Ordner“. */
async function oeffneEingang(page: Page, angaben = '&ordner=ein') {
  await oeffneSeite(page, `eingang${angaben}`);
  const dokumente = page.locator('section[aria-label="Dokumente"]');
  await dokumente.waitFor();
  const eingebunden = await page
    .locator('[data-ordner-zeile]')
    .waitFor({ timeout: 1500 })
    .then(
      () => true,
      () => false,
    );
  if (!eingebunden && angaben.includes('ordner=ein')) {
    await probeLaden(page);
    await page.evaluate(() => {
      const liste = document.querySelector('section[aria-label="Dokumente"]');
      if (!liste?.parentElement) throw new Error('Dokumentliste fehlt');
      const platz = document.createElement('div');
      platz.style.display = 'contents';
      liste.before(platz);
      window.ordnerProbe?.('stand', platz);
    });
    await page.locator('[data-ordner-zeile]').waitFor();
  }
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
    await expect(page.getByLabel('Ordner', { exact: true })).toHaveValue('');
    await expect(page.getByLabel('Nachsehen alle (Minuten)')).toHaveValue('5');
    await expect(page.getByLabel('Melden nach (Tagen)')).toHaveValue('3');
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
    await expect(page.getByLabel('Ordner', { exact: true })).toHaveValue(BEISPIEL_ORDNER);
    await expect(zustand).toHaveText('beobachtet');
    await expect(page.locator('[data-ordner-stand]')).toContainText('Zuletzt nachgesehen am 30.11.2026');
    await expect(page.locator('[data-ordner-seit]')).toContainText('Älteres bleibt unberührt liegen.');
    await expect(page.getByRole('region', { name: 'Zuletzt gelesen' })).toContainText('Zählerstand Strom.jpg');

    // „Jetzt nachsehen“ liest in der Vorschau nichts – und sagt das.
    await page.getByRole('button', { name: 'Jetzt nachsehen' }).click();
    await expect(page.locator('[data-ordner-meldung]')).toContainText('Vorschau');
  });

  test('Ordner von Hand eintragen: nur volle Pfade', async ({ page }) => {
    await oeffneOrdner(page);
    const feld = page.getByLabel('Ordner', { exact: true });
    const speichern = page.getByRole('button', { name: 'Speichern' }).first();
    await expect(speichern).toBeDisabled();
    await feld.fill('Bilder');
    await speichern.click();
    await expect(page.getByRole('alert')).toContainText('vollen Pfad');
    await feld.fill('\\\\NAS\\Scans');
    await speichern.click();
    await expect(page.getByRole('alert')).toHaveCount(0);
    await expect(speichern).toBeDisabled();
  });

  test('Abstand, Erinnerung, Unterordner und Art lassen sich einstellen', async ({ page }) => {
    await oeffneOrdner(page, '&ordner=ein');
    const abstand = page.getByLabel('Nachsehen alle (Minuten)');
    const speichern = page.getByRole('region', { name: 'Abstand und Erinnerung' }).getByRole('button', { name: 'Speichern' });
    await abstand.fill('0');
    await speichern.click();
    await expect(page.getByRole('alert')).toContainText('ganze Zahl von 1 bis 1440');
    await abstand.fill('30');
    await page.getByLabel('Melden nach (Tagen)').fill('7');
    await speichern.click();
    await expect(page.getByRole('alert')).toHaveCount(0);
    await expect(speichern).toBeDisabled();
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
    await expect(page.getByLabel('Ordner', { exact: true })).toBeDisabled();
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
