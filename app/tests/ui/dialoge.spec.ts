import { expect, test, type Page } from '@playwright/test';
import { oeffneSeite, unterseite } from './hilfen';

// Schritt 6 · R1 Dialoge und Formulare. Abläufe aus dem ersten echten Test, mit dem Beispielhaushalt
// nachgespielt: Konto anlegen (Datum tippen, markieren, Kalender, Tab, Enter), Rückmeldung nach dem
// Speichern, Dialog schließt, Kategorie ändern schließt.

/** Rückmeldung unten rechts (teile/Meldungen). */
function meldung(page: Page) {
  return page.locator('.meldungen .meldung').last();
}

/** Drückt die Maus im Feld und lässt sie weit außerhalb des Dialogs los (wie beim Markieren von Text). */
async function markierenUndAussenLoslassen(page: Page, feld: ReturnType<Page['locator']>) {
  const box = await feld.boundingBox();
  if (!box) throw new Error('Feld nicht sichtbar');
  await page.mouse.move(box.x + box.width - 8, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + 4, box.y + box.height / 2, { steps: 4 });
  await page.mouse.move(8, 880, { steps: 4 });
  await page.mouse.up();
}

test.describe('Bildvergleich Dialoge', () => {
  test('konto-neu-kalender', async ({ page }) => {
    await oeffneSeite(page, 'einstellungen&reiter=konten-und-banken');
    await page.locator('[data-konto-neu]').click();
    const dialog = page.locator('[data-seitenpanel]');
    await dialog.getByRole('textbox', { name: 'Name' }).fill('Notgroschen');
    // Schritt 10 · C: Das Anfangsdatum (mit Kalender) steht beim zweiten Weg.
    await dialog.getByRole('radio', { name: 'Anfangsstand an einem früheren Tag' }).check();
    await dialog.getByRole('button', { name: 'Kalender öffnen' }).click();
    await expect(page.getByRole('dialog', { name: 'Kalender November 2026' })).toBeVisible();
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('konto-neu-kalender.png');
  });
});

test('+ Neu › Konto: Datum tippen, markieren und außerhalb loslassen, Kalender, Tab, Enter – dann angelegt', async ({
  page,
}) => {
  await oeffneSeite(page, 'start');
  await page.getByRole('button', { name: '+ Neu' }).click();
  await page.getByRole('dialog', { name: 'Neu anlegen' }).getByRole('button', { name: /^Konto/ }).click();
  const dialog = page.getByRole('dialog', { name: 'Neu: Konto' });
  await dialog.getByRole('textbox', { name: 'Name' }).fill('Notgroschen');

  // Schritt 10 · C: Ein neues Konto beginnt mit „Stand heute laut Bank“; das Anfangsdatum steht beim zweiten Weg.
  await dialog.getByRole('radio', { name: 'Anfangsstand an einem früheren Tag' }).check();
  // Datum markieren und die Maus außerhalb des Fensters loslassen: Das Fenster bleibt offen.
  const datum = dialog.getByRole('textbox', { name: 'Anfangsdatum' });
  await expect(datum).toHaveValue('30.11.2026');
  await markierenUndAussenLoslassen(page, datum);
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole('textbox', { name: 'Name' })).toHaveValue('Notgroschen');

  // Tippen und Enter: schickt nicht ab und schließt nicht.
  await datum.fill('01.10.2026');
  await datum.press('Enter');
  await expect(dialog).toBeVisible();
  await expect(page.locator('.meldungen .meldung')).toHaveCount(0);
  await expect(datum).toHaveValue('01.10.2026');

  // Tab führt zum Kalender-Knopf; Enter öffnet den Kalender beim gewählten Monat.
  await datum.press('Tab');
  const kalenderKnopf = dialog.getByRole('button', { name: 'Kalender öffnen' });
  await expect(kalenderKnopf).toBeFocused();
  await page.keyboard.press('Enter');
  const kalender = page.getByRole('dialog', { name: 'Kalender Oktober 2026' });
  await expect(kalender).toBeVisible();
  await expect(kalender.getByRole('button', { name: '1. Oktober 2026', exact: true })).toBeFocused();
  // Esc schließt nur den Kalender, nicht das Fenster.
  await page.keyboard.press('Escape');
  await expect(kalender).toHaveCount(0);
  await expect(dialog).toBeVisible();

  // Mit Pfeilen zum 15. und Enter wählt den Tag – ohne abzusenden.
  await kalenderKnopf.click();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowRight');
  await expect(kalender.getByRole('button', { name: '16. Oktober 2026', exact: true })).toBeFocused();
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('Enter');
  await expect(kalender).toHaveCount(0);
  await expect(datum).toHaveValue('15.10.2026');
  await expect(dialog).toBeVisible();

  // Ein Klick in den Kalender liegt außerhalb des Fensters – auch das schließt es nicht.
  await kalenderKnopf.click();
  await kalender.getByRole('button', { name: 'Monat zurück' }).click();
  await page.getByRole('dialog', { name: 'Kalender September 2026' }).getByRole('button', { name: '30. September 2026', exact: true }).click();
  await expect(datum).toHaveValue('30.09.2026');
  await expect(dialog).toBeVisible();

  // Anlegen: Fenster zu, Meldung mit „Ansehen →“.
  await dialog.getByRole('button', { name: 'Konto anlegen' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(meldung(page)).toContainText('Konto „Notgroschen“ angelegt.');
  await expect(meldung(page)).toHaveClass(/meldung--gut/);
  await meldung(page).getByRole('button', { name: 'Ansehen →' }).click();
  await expect(unterseite(page, 'Konten und Banken')).toHaveAttribute('aria-current', 'page');
  const konto = page.locator('[data-seitenpanel]');
  await expect(konto.getByRole('heading', { level: 2 })).toHaveText('Notgroschen ändern');
  await expect(konto.getByRole('textbox', { name: 'Anfangsdatum' })).toHaveValue('30.09.2026');
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-konto-verwaltung]').filter({ hasText: 'Notgroschen' })).toContainText(
    'ab 30.09.2026',
  );
});

test('Konten und Banken: Konto anlegen mit Kalender → Meldung, Dialog zu, Konto in der Liste', async ({ page }) => {
  await oeffneSeite(page, 'einstellungen&reiter=konten-und-banken');
  const zeilen = page.locator('[data-konto-verwaltung]');
  await expect(zeilen).toHaveCount(6);
  await page.locator('[data-konto-neu]').click();
  const dialog = page.locator('[data-seitenpanel]');
  await expect(dialog.getByRole('heading', { level: 2 })).toHaveText('Neues Konto');
  // Die Knöpfe stehen in der Fußleiste, „Konto anlegen“ ist der eine rote.
  await expect(dialog.locator('.dialog__fuss .knopf--haupt')).toHaveText('Konto anlegen');

  // Fehler bleiben im Dialog stehen.
  await dialog.getByRole('button', { name: 'Konto anlegen' }).click();
  await expect(dialog.getByRole('alert')).toHaveText('Das Konto braucht einen Namen.');
  await expect(dialog).toBeVisible();

  await dialog.getByRole('textbox', { name: 'Name' }).fill('Haushaltskasse');
  await dialog.getByLabel('Zugang').selectOption('von_hand');
  // Schritt 10 · C: Das Anfangsdatum steht beim zweiten Weg („Anfangsstand an einem früheren Tag“).
  await dialog.getByRole('radio', { name: 'Anfangsstand an einem früheren Tag' }).check();
  const datum = dialog.getByRole('textbox', { name: 'Anfangsdatum' });
  await markierenUndAussenLoslassen(page, datum);
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: 'Kalender öffnen' }).click();
  await page.getByRole('dialog', { name: 'Kalender November 2026' }).getByRole('button', { name: '2. November 2026', exact: true }).click();
  await expect(datum).toHaveValue('02.11.2026');

  // Enter im Namen schickt nicht ab; Strg + Enter schon.
  await dialog.getByRole('textbox', { name: 'Name' }).press('Enter');
  await expect(dialog).toBeVisible();
  await expect(zeilen).toHaveCount(6);
  await dialog.getByRole('textbox', { name: 'Name' }).press('Control+Enter');

  await expect(dialog).toHaveCount(0);
  await expect(meldung(page)).toContainText('Konto „Haushaltskasse“ angelegt.');
  await expect(zeilen).toHaveCount(7);
  await expect(zeilen.filter({ hasText: 'Haushaltskasse' })).toContainText('ab 02.11.2026');
  // Es öffnet sich kein anderer Dialog („ändern“) von selbst.
  await expect(page.locator('dialog[open]')).toHaveCount(0);
});

test('Konto ändern: Speichern schließt mit Meldung, Abschnitte sind zu bedienen', async ({ page }) => {
  await oeffneSeite(page, 'einstellungen&reiter=konten-und-banken');
  await page.locator('[data-konto-verwaltung="5"]').click();
  const dialog = page.locator('[data-seitenpanel]');
  await expect(dialog.getByRole('heading', { level: 2 })).toHaveText('Kreditkarte ändern');
  // Unter den Feldern steht nur „Verwalten“ (zu).
  await expect(dialog.locator('.konto-panel__abschnitte > .abschnitt')).toHaveCount(1);
  const verwalten = dialog.locator('[data-konto-verwalten] .abschnitt__knopf');
  await expect(verwalten).toHaveAttribute('aria-expanded', 'false');
  await expect(dialog.locator('[data-konto-verwalten]')).toContainText('8 Buchungen');
  // Mit der Tastatur aufklappen.
  await verwalten.focus();
  await page.keyboard.press('Enter');
  await expect(dialog.getByRole('button', { name: 'Konto auflösen' })).toBeVisible();

  await dialog.getByRole('textbox', { name: 'Bank' }).fill('Consors Finanz Karte');
  await dialog.getByRole('button', { name: 'Änderungen speichern' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(meldung(page)).toContainText('Konto „Kreditkarte“ geändert.');
  await expect(page.locator('[data-konto-verwaltung="5"]')).toContainText('Consors Finanz Karte');
});

test('Buchung: Kategorie ändern → Dialog zu, Meldung', async ({ page }) => {
  await oeffneSeite(page, 'geld&reiter=buchungen');
  const zeile = page.locator('[data-buchung-zeile]').filter({ hasText: 'Elektro Beispiel GmbH' }).first();
  await zeile.click();
  const dialog = page.locator('[data-seitenpanel]');
  await dialog.getByRole('button', { name: 'Kategorie ändern' }).click();
  const wahl = dialog.getByRole('combobox', { name: /^Kategorie/ });
  const zweite = await wahl.locator('option').nth(2).getAttribute('value');
  await wahl.selectOption(zweite ?? '');
  await dialog.locator('.dialog__fuss').getByRole('button', { name: 'Speichern' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(meldung(page)).toBeVisible();
  await expect(meldung(page)).toHaveClass(/meldung--gut/);
});

test('Kategorien und Regeln: Name speichern schließt mit Meldung', async ({ page }) => {
  await oeffneSeite(page, 'einstellungen&reiter=kategorien-und-regeln');
  await page.locator('[data-kategorie-zeile]').filter({ hasText: 'Wohnen' }).first().click();
  const dialog = page.locator('[data-seitenpanel]');
  await dialog.getByRole('textbox', { name: 'Name', exact: true }).fill('Wohnen und Haus');
  await dialog.getByRole('button', { name: 'Name speichern' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(meldung(page)).toBeVisible();
});

test('Besitz: Gegenstand erfassen → Dialog zu, Meldung (kein Sprung in den Gegenstand)', async ({ page }) => {
  await oeffneSeite(page, 'besitz&reiter=gegenstaende');
  await page.getByRole('button', { name: '+ Gegenstand erfassen' }).click();
  const dialog = page.locator('[data-seitenpanel]');
  await dialog.getByRole('textbox', { name: 'Gegenstand' }).fill('Wasserkocher');
  await dialog.locator('.dialog__fuss').getByRole('button', { name: 'Speichern' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(meldung(page)).toContainText('Gegenstand erfasst.');
});

test('Konto-Dialog dunkel und bei 900 px: nichts läuft seitlich über', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.setViewportSize({ width: 900, height: 800 });
  await oeffneSeite(page, 'einstellungen&reiter=konten-und-banken');
  await page.locator('[data-konto-verwaltung="1"]').click();
  await page.locator('[data-seitenpanel] [data-konto-verwalten]').waitFor();
  const masse = await page.evaluate(() => [document.documentElement.scrollWidth, document.documentElement.clientWidth]);
  expect(masse[0]).toBeLessThanOrEqual(masse[1] ?? 0);
  await expect(page.locator('dialog[open] .knopf--haupt:visible')).toHaveCount(1);
});

test('Geld › Konten: „+ Konto hinzufügen“ öffnet gleich das Konto-Formular', async ({ page }) => {
  await oeffneSeite(page, 'geld&reiter=konten');
  await page.getByRole('button', { name: '+ Konto hinzufügen' }).click();
  const dialog = page.locator('[data-neu-dialog]');
  await expect(dialog.getByRole('textbox', { name: 'Name' })).toBeVisible();
  // „Abbrechen“ wie überall, kein „Zurück“; es schließt den Dialog.
  await expect(dialog.getByRole('button', { name: 'Zurück' })).toHaveCount(0);
  await dialog.getByRole('button', { name: 'Abbrechen' }).click();
  await expect(dialog).toHaveCount(0);
  await page.getByRole('button', { name: '+ Konto hinzufügen' }).click();
  await expect(dialog.getByRole('textbox', { name: 'Name' })).toBeVisible();
  // Der Erklärsatz steht hinter dem „?“, nicht mehr unter der Tabelle.
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  await expect(page.getByText('Den Stand rechnet das Programm selbst')).toHaveCount(0);
});
