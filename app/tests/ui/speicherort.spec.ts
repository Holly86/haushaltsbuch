// R2 · Speicherort und „vorläufig“: Ort wählen beim ersten Start, Hinweis bei OneDrive, Umzug
// (in der Vorschau ehrlich „nur im Programm“), Rückfrage zur alten Datei, Grund für „vorläufig“.
import { expect, test } from '@playwright/test';
import { gruppeOeffnen, oeffne, oeffneSeite, unterseite } from './hilfen';

const NUR_IM_PROGRAMM = /Nur im Programm: Die Vorschau im Browser kann keinen Ordner/;
const GRUND_LENA =
  'Kontoauszüge belegen den Stand bis 31.10.2026. Für die 30 Tage danach fehlt ein Nachweis. Umsätze aus dieser Zeit können noch fehlen.';

async function zurSicherung(page: import('@playwright/test').Page, angaben = '') {
  await oeffne(page, `zustand=offen${angaben}`);
  await page.locator('.datenstand').waitFor();
  await gruppeOeffnen(page, 'system');
  await unterseite(page, 'Daten und Sicherung').click();
  await page.getByRole('button', { name: 'Jetzt sichern' }).waitFor();
}

test.describe('Speicherort', () => {
  test('erster Start mit „Dokumente“ in OneDrive: lokaler Vorschlag mit Grund, Ordnerwahl nur im Programm', async ({
    page,
  }) => {
    await oeffne(page, 'zustand=neu&ort=onedrive');
    const ort = page.locator('[data-speicherort]');
    await expect(ort).toContainText('Speicherort');
    await expect(ort).toContainText('C:\\Users\\Beispiel\\Haushaltsbuch');
    await expect(page.locator('[data-ort-vorschlag]')).toContainText('„OneDrive - Beispiel GmbH“');
    await expect(page.locator('[data-ort-vorschlag]')).toContainText('nur auf diesem PC');
    await page.getByRole('button', { name: 'Anderen Ordner wählen …' }).click();
    await expect(page.locator('[data-ort-fehler]')).toHaveText(NUR_IM_PROGRAMM);
    // Anlegen geht weiter wie bisher.
    await page.getByLabel('Name des Haushalts').fill('Probe');
    await page.getByLabel('Haushalts-Passphrase').fill('lang-genug-1');
    await page.getByLabel('Passphrase wiederholen').fill('lang-genug-1');
    await page.getByRole('button', { name: 'Haushalt anlegen' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Start' })).toBeVisible();
  });

  test('erster Start ohne OneDrive: kein Grund, Ort sichtbar', async ({ page }) => {
    await oeffne(page, 'zustand=neu');
    await expect(page.locator('[data-speicherort]')).toContainText('Documents');
    await expect(page.locator('[data-ort-vorschlag]')).toHaveCount(0);
  });

  test('Entsperren: Hinweis bei OneDrive, Speicherort ändern und andere Datei nur im Programm', async ({ page }) => {
    await oeffne(page, 'zustand=gesperrt&ort=onedrive');
    await expect(page.locator('[data-ort-hinweis]')).toContainText('„OneDrive - Beispiel GmbH“');
    await expect(page.locator('[data-ort-hinweis]')).toContainText('Speicherort ändern');
    await page.getByLabel('Haushalts-Passphrase').fill('beispielhaushalt');
    await page.getByRole('button', { name: 'Speicherort ändern …' }).click();
    await expect(page.locator('[data-ort-fehler]')).toHaveText(NUR_IM_PROGRAMM);
    await page.getByRole('button', { name: 'Andere Haushaltsdatei öffnen …' }).click();
    await expect(page.locator('[data-ort-fehler]')).toHaveText(NUR_IM_PROGRAMM);
    // Öffnen geht weiter.
    await page.getByRole('button', { name: 'Öffnen', exact: true }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Start' })).toBeVisible();
  });

  test('ohne OneDrive kein Hinweis', async ({ page }) => {
    await oeffne(page, 'zustand=gesperrt');
    await expect(page.locator('[data-ort-hinweis]')).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Speicherort ändern …' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Andere Haushaltsdatei öffnen …' })).toBeVisible();
  });

  test('Daten und Sicherung: Hinweis offen, Knöpfe da, Umzug nur im Programm', async ({ page }) => {
    await zurSicherung(page, '&ort=onedrive');
    const abschnitt = page.getByRole('region', { name: 'Wo die Daten liegen' });
    await expect(abschnitt.locator('[data-ort-hinweis]')).toBeVisible();
    await expect(abschnitt).toContainText('OneDrive - Beispiel GmbH');
    await abschnitt.getByRole('button', { name: 'Speicherort ändern …' }).click();
    await expect(abschnitt.locator('[data-ort-fehler]')).toHaveText(NUR_IM_PROGRAMM);
    await abschnitt.getByRole('button', { name: 'Andere Haushaltsdatei öffnen …' }).click();
    await expect(abschnitt.locator('[data-ort-fehler]')).toHaveText(NUR_IM_PROGRAMM);
    await expect(page).toHaveScreenshot('speicherort-sicherung.png', {
      fullPage: true,
    });
  });

  test('nach dem Umzug: alte Datei nur auf ausdrücklichen Wunsch entfernen', async ({ page }) => {
    await zurSicherung(page, '&alte=1');
    const dialog = page.locator('[data-alte-datei-dialog]');
    await expect(dialog).toBeVisible();
    await expect(dialog).toContainText('Alte Haushaltsdatei entfernen?');
    await expect(page).toHaveScreenshot('speicherort-alte-datei.png');
    // Schließen heißt: später entscheiden – der Hinweis bleibt stehen.
    await page.keyboard.press('Escape');
    await expect(dialog).toHaveCount(0);
    await expect(page.locator('[data-alte-datei]')).toBeVisible();
    await page.getByRole('button', { name: 'Entscheiden …' }).click();
    await dialog.getByRole('button', { name: 'Behalten' }).click();
    await expect(page.locator('[data-alte-datei]')).toHaveCount(0);
    await expect(page.getByText('bleibt unter', { exact: false }).first()).toBeVisible();
  });

  test('Entsperren nach dem Umzug: Rückfrage zur alten Datei', async ({ page }) => {
    await oeffne(page, 'zustand=gesperrt&alte=1');
    const dialog = page.locator('[data-alte-datei-dialog]');
    await dialog.getByRole('button', { name: 'Endgültig entfernen' }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.locator('[data-ort-meldung]')).toContainText('Es wurde nichts gelöscht');
  });

  test('Bilder: Entsperren mit Hinweis (hell, dunkel 900 px), erster Start', async ({ page }) => {
    await oeffne(page, 'zustand=gesperrt&ort=onedrive');
    await expect(page).toHaveScreenshot('speicherort-entsperren.png', {
      fullPage: true,
    });
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.setViewportSize({ width: 900, height: 900 });
    await expect(page).toHaveScreenshot('speicherort-entsperren-dunkel-900px.png', { fullPage: true });
    await page.emulateMedia({ colorScheme: 'light' });
    await page.setViewportSize({ width: 1440, height: 900 });
    await oeffne(page, 'zustand=neu&ort=onedrive');
    await expect(page).toHaveScreenshot('speicherort-erster-start.png', {
      fullPage: true,
    });
  });
});

test.describe('vorläufig', () => {
  test('Kopfleiste: „1 Konto vorläufig“ öffnet Liste mit Grund und Sprung zum Konto', async ({ page }) => {
    await oeffneSeite(page, 'start');
    const knopf = page.getByRole('button', { name: /1 Konto vorläufig/ });
    await knopf.click();
    const liste = page.locator('[data-vorlaeufig-liste]');
    await expect(liste).toContainText('Girokonto Lena');
    await expect(liste).toContainText('vorläufig · Nachweis bis 31.10.');
    await expect(liste).toContainText(GRUND_LENA);
    await expect(liste).not.toContainText('Abruf');
    await expect(page).toHaveScreenshot('vorlaeufig-liste.png');
    await liste.getByRole('button', { name: 'Konto ansehen →' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Konten' })).toBeVisible();
    const kontoDialog = page.locator('[data-seitenpanel]');
    await expect(kontoDialog).toContainText('Girokonto Lena');
    await expect(kontoDialog.locator('[data-vorlaeufig-grund]')).toContainText(GRUND_LENA);
  });

  test('Konten: Zeichen mit Kurzinfo in der Zeile, der ganze Grund im Dialog des Kontos', async ({ page }) => {
    await oeffneSeite(page, 'konten');
    // Schritt 10 · A: kein Absatz mehr unter der Tabelle – das Zeichen nennt den Grund kurz.
    await expect(page.locator('[data-vorlaeufig-grund="3"]')).toContainText('vorläufig · Nachweis bis 31.10.');
    await expect(page.locator('[data-vorlaeufig-grund="3"]')).toContainText('Seit 30 Tagen ohne Nachweis – belegt bis 31.10.2026.');
    // Belegte Konten haben kein Zeichen.
    await expect(page.locator('[data-vorlaeufig-grund="1"]')).toHaveCount(0);
    await page.locator('[data-konto-zeile="3"]').click();
    await expect(page.locator('[data-seitenpanel] [data-vorlaeufig-grund="3"]')).toContainText(GRUND_LENA);
  });

  test('Bild: Liste dunkel und schmal', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.setViewportSize({ width: 900, height: 800 });
    await oeffneSeite(page, 'start');
    await page.getByRole('button', { name: /1 Konto vorläufig/ }).click();
    await expect(page.locator('[data-vorlaeufig-liste]')).toBeVisible();
    await expect(page).toHaveScreenshot('vorlaeufig-liste-dunkel-900px.png');
  });
});
