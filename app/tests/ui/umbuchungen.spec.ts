import { expect, test, type Page } from '@playwright/test';
import { oeffne, oeffneSeite } from './hilfen';

// Schritt 7 · U · Umbuchungen (docs/PLAN-SCHRITT-7.md). Daten: Beispielhaushalt aus dem Kern
// (vorschau-daten.json) – Lenas Sparrate aufs Tagesgeld ist regelmäßig, aber noch nicht im Plan.
// Gespeichert wird in der Vorschau nichts; geprüft werden Anzeige, Vorbelegung und Rückmeldung.

async function buchungen(page: Page, breite = 1440): Promise<void> {
  await page.setViewportSize({ width: breite, height: 900 });
  await oeffne(page, 'zustand=offen&seite=geld&reiter=buchungen');
  await page.locator('[data-buchung-zeile]').first().waitFor();
  await page.locator('.bu-fuss').waitFor();
}

async function startMitAllen(page: Page) {
  await oeffneSeite(page, 'start');
  await page.locator('[data-zu-erledigen]').waitFor();
  const alle = page.getByRole('button', { name: /^Alle \d+ zeigen$/ });
  if (await alle.isVisible()) await alle.click();
}

async function umbuchungsFormular(page: Page) {
  await startMitAllen(page);
  const zeile = page.locator('[data-aufgabe]').filter({ hasText: 'Girokonto Lena → Tagesgeld' });
  const knopf = zeile.locator('.aufgabe__zeile');
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
  await expect(zeile.locator('.aufgabe__etikett')).toHaveText('Umbuchung?');
  await zeile.getByRole('button', { name: 'Als regelmäßige Umbuchung planen …' }).click();
  const dialog = page.locator('[data-vorschlag-dialog="umbuchung"]');
  await dialog.locator('[data-umbuchung-formular]').waitFor();
  return dialog;
}

test.describe('Bildvergleich Umbuchungen', () => {
  test('umbuchung-formular', async ({ page }) => {
    await umbuchungsFormular(page);
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('umbuchung-formular.png');
  });

  test('umbuchung-formular-dunkel-schmal', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.setViewportSize({ width: 900, height: 900 });
    const dialog = await umbuchungsFormular(page);
    await dialog.getByRole('button', { name: /Zugehörige Buchungen/ }).click();
    await page.mouse.move(450, 5);
    await expect(page).toHaveScreenshot('umbuchung-formular-dunkel-schmal.png');
    const masse = await page.evaluate(() => ({
      inhalt: document.documentElement.scrollWidth,
      fenster: document.documentElement.clientWidth,
    }));
    expect(masse.inhalt).toBeLessThanOrEqual(masse.fenster);
  });

  test('umbuchungen-im-monat', async ({ page }) => {
    await buchungen(page);
    await page.locator('[data-umbuchungen-knopf]').click();
    await page.locator('[data-umbuchungen-dialog]').waitFor();
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('umbuchungen-im-monat.png');
  });
});

test('Zu erledigen: regelmäßige Umbuchung vorausgefüllt planen – von, an, Betrag, Rhythmus, nächster Termin', async ({
  page,
}) => {
  const dialog = await umbuchungsFormular(page);
  await expect(dialog.locator('[data-vorschlag-kopf]')).toContainText('Vorausgefüllt aus 2 Umbuchungen');
  await expect(dialog.locator('[data-umbuchung-feld="name"]')).toHaveValue('Sparrate');
  await expect(dialog.locator('[data-umbuchung-feld="von"] option:checked')).toHaveText('Girokonto Lena');
  await expect(dialog.locator('[data-umbuchung-feld="an"] option:checked')).toHaveText('Tagesgeld');
  await expect(dialog.locator('[data-umbuchung-feld="betrag"]')).toHaveValue('50,00');
  await expect(dialog.locator('[data-umbuchung-feld="rhythmus"]')).toHaveValue('monatlich');
  await expect(dialog.locator('[data-umbuchung-feld="naechster"]')).toHaveValue('16.12.2026');
  // „An Konto“ bietet das Ausgangskonto nicht an, dafür ein eigenes Konto außerhalb.
  await expect(dialog.locator('[data-umbuchung-feld="an"] option', { hasText: 'Girokonto Lena' })).toHaveCount(0);
  await expect(dialog.locator('[data-umbuchung-feld="an"]')).toContainText('Eigenes Konto außerhalb des Programms');
  // Genau ein roter Hauptknopf.
  await expect(dialog.locator('.knopf--haupt')).toHaveCount(1);
  await expect(dialog.locator('.knopf--haupt')).toHaveText('Umbuchung planen');
  await dialog.locator('.knopf--haupt').click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator('.meldungen')).toContainText(
    'Hier würde die regelmäßige Umbuchung jetzt geplant',
  );
  await expect(page.locator('[data-aufgabe]').filter({ hasText: 'Girokonto Lena → Tagesgeld' })).toHaveCount(0);
});

test('Formular: Fehler des Kerns bleibt im Dialog stehen, Esc schließt ohne Speichern', async ({ page }) => {
  const dialog = await umbuchungsFormular(page);
  await dialog.locator('[data-umbuchung-feld="name"]').fill('');
  await dialog.locator('[data-umbuchung-feld="name"]').fill(' ');
  await dialog.locator('.knopf--haupt').click();
  await expect(dialog.getByRole('alert')).toContainText('Bitte einen Namen eingeben.');
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  await expect(page.locator('[data-aufgabe]').filter({ hasText: 'Girokonto Lena → Tagesgeld' })).toHaveCount(1);
});

test('Buchungen: „6 Umbuchungen erkannt, davon 6 regelmäßig“ öffnet die Liste, eine Zeile die Buchung', async ({
  page,
}) => {
  await buchungen(page);
  const knopf = page.locator('[data-umbuchungen-knopf]');
  await expect(knopf).toHaveText('6 Umbuchungen erkannt, davon 6 regelmäßig');
  await knopf.click();
  const dialog = page.locator('[data-umbuchungen-dialog]');
  await expect(dialog.locator('[data-umbuchung-zeile]')).toHaveCount(6);
  const sparrate = dialog.locator('[data-umbuchung-zeile]').filter({ hasText: 'Girokonto Lena → Tagesgeld' });
  await expect(sparrate).toContainText('monatlich · noch nicht geplant');
  await expect(sparrate).toContainText('beide Seiten verbunden');
  await expect(sparrate).toContainText('50,00 €');
  await expect(dialog.locator('[data-umbuchung-zeile]').filter({ hasText: 'monatlich · geplant' })).toHaveCount(5);
  await expect(dialog).toContainText('zählen weder als Einnahme noch als Ausgabe');
  await sparrate.click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator('[data-seitenpanel]')).toContainText('Umbuchung');
});

test('Buchungen: Oktober nennt auch die einzelne Umbuchung (nicht regelmäßig)', async ({ page }) => {
  await buchungen(page);
  await page.getByRole('button', { name: 'Monat zurück' }).click();
  const knopf = page.locator('[data-umbuchungen-knopf]');
  await expect(knopf).toHaveText('7 Umbuchungen erkannt, davon 6 regelmäßig');
  await knopf.focus();
  await page.keyboard.press('Enter');
  const dialog = page.locator('[data-umbuchungen-dialog]');
  await expect(dialog.locator('[data-umbuchung-zeile]').filter({ hasText: 'einzeln' })).toHaveCount(1);
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
});

// Umbuchungen ohne Plan und wechselnder Tag zwischen zwei Posten

test('Buchungen › Umbuchungen: „Planen →“ bei „noch nicht geplant“ öffnet das vorausgefüllte Formular', async ({
  page,
}) => {
  await buchungen(page);
  await page.locator('[data-umbuchungen-knopf]').click();
  const dialog = page.locator('[data-umbuchungen-dialog]');
  // Nur die ungeplante Reihe (Sparrate) hat den Knopf; geplante nicht.
  await expect(dialog.locator('[data-umbuchung-planen]')).toHaveCount(1);
  const planen = dialog.getByRole('button', {
    name: 'Girokonto Lena → Tagesgeld als regelmäßige Umbuchung planen',
  });
  await expect(planen).toHaveText('Planen →');
  await planen.click();
  await expect(dialog).toHaveCount(0);
  const formular = page.locator('[data-vorschlag-dialog="umbuchung"]');
  await formular.locator('[data-umbuchung-formular]').waitFor();
  await expect(formular.locator('[data-umbuchung-feld="name"]')).toHaveValue('Sparrate');
  await expect(formular.locator('[data-umbuchung-feld="betrag"]')).toHaveValue('50,00');
  await expect(formular.locator('[data-umbuchung-feld="naechster"]')).toHaveValue('16.12.2026');
});

test('Monatsblatt: Haushaltsgeld Tom sagt, dass ab Dezember der 28. gilt (wie die Vorschau)', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await oeffne(page, 'zustand=offen&seite=plan&reiter=monatsblatt');
  const zeile = page.locator('.blatt__zeile').filter({ hasText: 'Haushaltsgeld Tom' });
  await zeile.first().waitFor();
  await expect(zeile.locator('[data-tageswechsel]')).toHaveText(
    'Ab Dezember 2026 am 28. („Haushaltsgeld Tom (nach Gehalt)“)',
  );
  await expect(
    page.locator('.blatt__zeile').filter({ hasText: 'Haushaltsgeld Lena' }).locator('[data-tageswechsel]'),
  ).toHaveCount(0);
});
