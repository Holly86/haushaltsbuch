import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffneSeite } from './hilfen';

// Schritt 10 · V: Vergleich mit Durchschnittshaushalten, Kalender-Datei, Bons vom Handy.
// Daten: crates/kern/src/vorschau_daten/vergleich.rs (alles aus dem Kern; nur erfundene Werte).

async function vergleichOeffnen(page: Page, angaben = '') {
  await oeffneSeite(page, `auswertungen${angaben}`);
  await page.locator('[data-ansicht="vergleich"]').click();
  const dialog = page.locator('dialog[open][data-vergleich]');
  await dialog.waitFor();
  return dialog;
}

test.describe('Vergleich mit Durchschnittshaushalten', () => {
  test('zeigt je Bereich eigenen Wert, Durchschnitt, Unterschied und Balken', async ({ page }) => {
    const dialog = await vergleichOeffnen(page);
    await expect(dialog.getByRole('heading', { name: 'Vergleich mit Durchschnittshaushalten' })).toBeVisible();
    await expect(dialog.locator('[data-vergleich-zeitraum]')).toHaveText('Durchschnitt aus 12 Monaten (November 2025 bis Oktober 2026)');
    await expect(dialog.getByText('Haushalte mit 3 Personen · Statistik 2025')).toBeVisible();
    await expect(dialog.locator('[data-vergleich-groesse]')).toHaveValue('3');

    // Gesamtzeile und zwölf Bereiche.
    await expect(dialog.locator('[data-vergleich-zeile]')).toHaveCount(13);
    const gesamt = dialog.locator('[data-vergleich-zeile="insgesamt"]');
    await expect(gesamt.locator('[data-kennzahl="vergleich:durchschnitt:insgesamt:3"]')).toHaveText('4.546,00 €');
    const nahrung = dialog.locator('[data-vergleich-zeile="nahrung"]');
    await expect(nahrung.locator('[data-kennzahl="vergleich:durchschnitt:nahrung:3"]')).toHaveText('679,00 €');
    await expect(nahrung.locator('[data-kennzahl="vergleich:eigen:nahrung"]')).toHaveText(/^\d[\d.]*,\d\d €$/);
    await expect(nahrung.locator('[data-kennzahl="vergleich:unterschied:nahrung:3"]')).toHaveText(/^[+−]\d[\d.]*,\d\d €$/);
    await expect(nahrung.locator('.vg-prozent')).toHaveText(/^[+−±]\d+ %$/);
    await expect(nahrung.locator('.vg-balken')).toHaveCount(2);

    // Kein Ratschlag; Quelle und Lizenz stehen sichtbar da.
    await expect(dialog.getByText('Kein Ratschlag – nur ein Vergleich.')).toBeVisible();
    await expect(dialog.locator('[data-vergleich-quelle]')).toContainText('Statistisches Bundesamt (Destatis), Laufende Wirtschaftsrechnungen 2025');
    await expect(dialog.locator('[data-vergleich-quelle]')).toContainText('Datenlizenz Deutschland – Namensnennung – Version 2.0');
    await expect(dialog.locator('[data-vergleich-nicht]')).toContainText('Versicherungen');

    // Gleiche Zahl = gleicher Wert: Jede Kennzahl steht im Dialog genau einmal je Name mit einem Text.
    for (const [name, texte] of Object.entries(await kennzahlen(page))) {
      expect(new Set(texte).size, name).toBe(1);
    }
  });

  test('ein Wert öffnet den Rechenweg; Hinweise stehen hinter „?“', async ({ page }) => {
    const dialog = await vergleichOeffnen(page);
    const wert = dialog.locator('[data-vergleich-zeile="nahrung"] [data-spalte="eigen"] button');
    const text = (await wert.locator('.zahl').textContent()) ?? '';
    await wert.click();
    const weg = page.locator('dialog[open][data-vergleich-rechenweg]');
    await expect(weg).toBeVisible();
    await expect(weg.getByText(/Ausgaben in 12 Monaten/).first()).toBeVisible();
    await expect(weg.getByText('Geteilt durch 12 Monate (auf Cent gerundet)')).toBeVisible();
    await expect(weg.locator('.rechenweg__ergebnis [data-kennzahl="vergleich:eigen:nahrung"]')).toHaveText(text);
    await page.keyboard.press('Escape');
    await expect(weg).toBeHidden();
    await expect(dialog).toBeVisible();

    // Durchschnitt: Rechenweg nennt die Statistik.
    await dialog.locator('[data-vergleich-zeile="wohnen"] [data-spalte="durchschnitt"] button').click();
    await expect(page.locator('dialog[open][data-vergleich-rechenweg]')).toContainText('Haushalte mit 3 Personen, je Monat (Destatis, Laufende Wirtschaftsrechnungen 2025)');
    await page.keyboard.press('Escape');

    await dialog.getByRole('button', { name: /Was der Vergleich sagt/ }).click();
    await expect(page.getByText(/unterstellte Miete/)).toBeVisible();
    await expect(page.getByText(/keine Empfehlung/)).toBeVisible();
  });

  test('Haushaltsgröße ändern wählt die andere Spalte und meldet es', async ({ page }) => {
    const dialog = await vergleichOeffnen(page);
    await dialog.locator('[data-vergleich-groesse]').selectOption('5');
    await expect(dialog.getByText('Haushalte mit 5 und mehr Personen · Statistik 2025')).toBeVisible();
    await expect(dialog.locator('[data-kennzahl="vergleich:durchschnitt:nahrung:5"]')).toHaveText('884,00 €');
    await expect(page.getByText('Verglichen wird jetzt mit Haushalten mit 5 oder mehr Personen.')).toBeVisible();
  });

  test('ohne Haushaltsgröße fragt der Dialog nach statt anzunehmen', async ({ page }) => {
    const dialog = await vergleichOeffnen(page, '&vergleich=frage');
    await expect(dialog.locator('[data-vergleich-frage]')).toContainText('Wie viele Personen leben im Haushalt?');
    await expect(dialog.locator('[data-vergleich-frage]')).toContainText('Im Programm sind 2 Personen eingetragen (Tom, Lena)');
    await expect(dialog.locator('[data-vergleich-zeile]')).toHaveCount(0);
    await dialog.locator('[data-groesse="2"]').click();
    await expect(dialog.locator('[data-vergleich-zeile]')).toHaveCount(13);
    await expect(dialog.locator('[data-kennzahl="vergleich:durchschnitt:insgesamt:2"]')).toHaveText('3.771,00 €');
  });

  test('zu wenige Monate: ehrlich kein Vergleich', async ({ page }) => {
    const dialog = await vergleichOeffnen(page, '&vergleich=kurz');
    await expect(dialog.locator('[data-vergleich-leer]')).toContainText('Noch kein Vergleich');
    await expect(dialog.locator('[data-vergleich-leer]')).toContainText('Ab 3 abgeschlossenen Monaten');
    await expect(dialog.locator('[data-vergleich-zeile]')).toHaveCount(0);
  });

  test('Kategoriedialog hat das Feld „Bereich für den Vergleich“', async ({ page }) => {
    await oeffneSeite(page, 'einstellungen&reiter=kategorien-und-regeln');
    await page.getByRole('button', { name: /^Lebensmittel/ }).first().click();
    const dialog = page.locator('dialog[open]');
    await expect(dialog.getByRole('heading', { name: /Bereich für den Vergleich/ })).toBeVisible();
    const felder = dialog.locator('[data-vergleich-bereiche] select');
    await expect(felder).toHaveCount(3); // Lebensmittel, Supermarkt, Bäcker und Markt
    await expect(felder.first().locator('option').first()).toHaveText('Standard: Lebensmittel und Getränke');
    await felder.first().selectOption('nicht');
    await expect(felder.first()).toHaveValue('nicht');
    await expect(page.getByText(/Die Zuordnung gilt hier nur bis zum Neuladen/)).toBeVisible();
    // Einnahmen werden nicht verglichen: kein Feld.
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: /^Gehalt/ }).first().click();
    await expect(page.locator('dialog[open]').getByText('Bereich für den Vergleich')).toHaveCount(0);
  });

  for (const schema of ['light', 'dark'] as const) {
    test(`Bild: Vergleich (${schema})`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: schema });
      const dialog = await vergleichOeffnen(page);
      await expect(dialog).toHaveScreenshot(`vergleich-${schema}.png`);
    });
  }

  test('900 px: kein seitliches Überlaufen', async ({ page }) => {
    await page.setViewportSize({ width: 900, height: 900 });
    const dialog = await vergleichOeffnen(page);
    const breit = await dialog.locator('.dialog__inhalt').evaluate((e) => e.scrollWidth - e.clientWidth);
    expect(breit).toBeLessThanOrEqual(1);
    expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
    await expect(dialog).toHaveScreenshot('vergleich-900.png');
  });
});

async function kalenderOeffnen(page: Page) {
  await oeffneSeite(page, 'start');
  await page.getByRole('button', { name: /^Offene Fristen: / }).click();
  await page.locator('[data-kalender-knopf]').click();
  const dialog = page.locator('dialog[open][data-kalender-export]');
  await dialog.waitFor();
  await dialog.locator('[data-kalender-zusammenfassung]').waitFor();
  return dialog;
}

test.describe('Kalender-Datei', () => {
  test('Vorbelegung: alle Arten, ein Jahr, Erinnerung 7 Tage, mit Beträgen und Hinweis', async ({ page }) => {
    const dialog = await kalenderOeffnen(page);
    await expect(dialog.locator('[data-kalender-art]')).toHaveCount(5);
    for (const kaestchen of await dialog.locator('[data-kalender-art]').all()) await expect(kaestchen).toBeChecked();
    await expect(dialog.getByRole('textbox', { name: 'Von' })).toHaveValue('30.11.2026');
    await expect(dialog.getByRole('textbox', { name: 'Bis' })).toHaveValue('30.11.2027');
    await expect(dialog.locator('[data-kalender-erinnerung]')).toHaveValue('7');
    await expect(dialog.locator('[data-kalender-ohne-betraege]')).not.toBeChecked();
    await expect(dialog.getByText(/Kalender sind oft mit anderen geteilt/)).toBeVisible();
    await expect(dialog.locator('[data-kalender-zusammenfassung]')).toHaveText('11 Termine vom 30.11.2026 bis 30.11.2027');
    await expect(dialog.locator('[data-kalender-termine] li')).toHaveCount(11);
    await expect(dialog.locator('[data-kalender-termine]')).toContainText('Zahlung fällig: Kfz-Versicherung (jährlich) – 412,80 €');
    await expect(dialog.locator('.knopf--haupt')).toHaveCount(1);
  });

  test('Auswahl ändert die Liste; „ohne Beträge“ nimmt die Beträge heraus', async ({ page }) => {
    const dialog = await kalenderOeffnen(page);
    await dialog.locator('[data-kalender-ohne-betraege]').check();
    await expect(dialog.locator('[data-kalender-termine]')).not.toContainText('€');
    await expect(dialog.locator('[data-kalender-termine]')).toContainText('Zahlung fällig: Kfz-Versicherung (jährlich)');
    for (const art of ['kuendigung', 'vertragsende', 'zahlung', 'besitz']) await dialog.locator(`[data-kalender-art="${art}"]`).uncheck();
    await expect(dialog.locator('[data-kalender-zusammenfassung]')).toHaveText('3 Termine vom 30.11.2026 bis 30.11.2027');
    await expect(dialog.locator('[data-kalender-termine]')).toContainText('Steuererklärung 2026 abgeben');
    // Nichts gewählt: Fehler sichtbar, Speichern gesperrt.
    await dialog.locator('[data-kalender-art="steuer"]').uncheck();
    await expect(dialog.getByRole('alert')).toHaveText('Bitte mindestens eine Art von Terminen wählen.');
    await expect(dialog.locator('[data-kalender-speichern]')).toBeDisabled();
    await dialog.locator('[data-kalender-art="steuer"]').check();
    // Zeitraum ohne Termine.
    await dialog.getByRole('textbox', { name: 'Bis' }).fill('01.12.2026');
    await expect(dialog.locator('[data-kalender-zusammenfassung]')).toHaveText('keine Termine vom 30.11.2026 bis 01.12.2026');
    await expect(dialog.locator('[data-kalender-speichern]')).toBeDisabled();
  });

  test('Speichern liefert eine gültige ICS-Datei, schließt und meldet', async ({ page }) => {
    const dialog = await kalenderOeffnen(page);
    await dialog.locator('[data-kalender-ohne-betraege]').check();
    const [download] = await Promise.all([page.waitForEvent('download'), dialog.locator('[data-kalender-speichern]').click()]);
    expect(download.suggestedFilename()).toBe('Haushaltsbuch-Termine-2026-11-30.ics');
    const strom = await download.createReadStream();
    const teile: Buffer[] = [];
    for await (const teil of strom) teile.push(teil as Buffer);
    const text = Buffer.concat(teile).toString('utf8');
    expect(text.startsWith('BEGIN:VCALENDAR\r\nVERSION:2.0\r\n')).toBe(true);
    expect(text.endsWith('END:VCALENDAR\r\n')).toBe(true);
    expect(text.match(/BEGIN:VEVENT/g)?.length).toBe(11);
    expect(text).toContain('DTSTART;VALUE=DATE:20261215');
    expect(text).toContain('@haushaltsbuch.invalid');
    expect(text).not.toContain('€');
    for (const zeile of text.split('\r\n')) expect(Buffer.byteLength(zeile, 'utf8')).toBeLessThanOrEqual(75);
    await expect(dialog).toBeHidden();
    await expect(page.locator('.meldung')).toContainText('Haushaltsbuch-Termine-2026-11-30.ics');
  });

  for (const schema of ['light', 'dark'] as const) {
    test(`Bild: Kalender-Datei (${schema})`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: schema });
      const dialog = await kalenderOeffnen(page);
      await expect(dialog).toHaveScreenshot(`kalender-export-${schema}.png`);
    });
  }

  test('900 px und Tastatur', async ({ page }) => {
    await page.setViewportSize({ width: 900, height: 900 });
    const dialog = await kalenderOeffnen(page);
    expect(await dialog.locator('.dialog__inhalt').evaluate((e) => e.scrollWidth - e.clientWidth)).toBeLessThanOrEqual(1);
    // Das erste Kästchen mit der Tastatur umschalten.
    await dialog.locator('[data-kalender-art="kuendigung"]').focus();
    await page.keyboard.press('Space');
    await expect(dialog.locator('[data-kalender-art="kuendigung"]')).not.toBeChecked();
    await expect(dialog.locator('[data-kalender-zusammenfassung]')).toHaveText('8 Termine vom 30.11.2026 bis 30.11.2027');
    await page.keyboard.press('Escape');
    await expect(dialog).toBeHidden();
  });
});

async function handyOeffnen(page: Page, angaben = '') {
  await oeffneSeite(page, `eingang${angaben}`);
  await page.locator('[data-handy-knopf]').click();
  const dialog = page.locator('dialog[open][data-handy-bons]');
  await dialog.waitFor();
  return dialog;
}

test.describe('Bons vom Handy', () => {
  test('zeigt gefundene Cloud-Ordner, den Vorschlag und die Schritte fürs Handy', async ({ page }) => {
    const dialog = await handyOeffnen(page);
    await expect(dialog.locator('[data-handy-ordner]')).toHaveCount(3);
    const erster = dialog.locator('[data-handy-ordner="onedrive-privat"]');
    await expect(erster).toContainText('OneDrive (privat)');
    await expect(erster).toContainText('C:\\Users\\Lena\\OneDrive\\Haushaltsbuch-Bons');
    await expect(erster.locator('input')).toBeChecked();
    await expect(dialog.locator('[data-handy-schritte] li')).toHaveCount(4);
    await expect(dialog.locator('[data-handy-schritte]')).toContainText('App „OneDrive“');
    await expect(dialog.getByText(/Maximale Kompatibilität/)).toBeVisible();
    // Andere Wahl: andere Schritte. Angelegt wird erst auf Klick.
    await dialog.locator('[data-handy-ordner="dropbox"] input').check();
    await expect(dialog.locator('[data-handy-schritte]')).toContainText('App „Dropbox“');
    await expect(dialog.locator('[data-handy-einrichten]')).toHaveText('Ordner anlegen und beobachten');
    await expect(dialog.locator('.knopf--haupt')).toHaveCount(1);
  });

  test('Einrichten schließt, meldet und zeigt den Ordner danach als beobachtet', async ({ page }) => {
    const dialog = await handyOeffnen(page);
    await dialog.locator('[data-handy-ordner="dropbox"] input').check();
    await dialog.locator('[data-handy-einrichten]').click();
    await expect(dialog).toBeHidden();
    await expect(page.locator('.meldung')).toContainText('Ordner „C:\\Users\\Lena\\Dropbox\\Haushaltsbuch-Bons“ angelegt.');
    await page.locator('[data-handy-knopf]').click();
    const wieder = page.locator('dialog[open][data-handy-bons]');
    await expect(wieder.locator('[data-handy-ordner="dropbox"]')).toContainText('wird beobachtet');
    await expect(wieder.locator('[data-handy-ordner="dropbox"] input')).toBeChecked();
    await expect(wieder.locator('[data-handy-einrichten]')).toHaveCount(0);
    await expect(wieder.locator('[data-handy-schritte] li')).toHaveCount(4);
  });

  test('ohne Cloud-Ordner: ein Satz, was stattdessen geht', async ({ page }) => {
    const dialog = await handyOeffnen(page, '&handy=ohne');
    await expect(dialog.locator('[data-handy-leer]')).toContainText('kein Ordner von OneDrive, Google Drive, Dropbox oder iCloud gefunden');
    await expect(dialog.locator('[data-handy-einrichten]')).toHaveCount(0);
    await dialog.getByRole('button', { name: 'Zu den Ordner-Einstellungen →' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Anbindungen' })).toBeVisible();
  });

  test('nur zum Ansehen geöffnet: Einrichten gesperrt', async ({ page }) => {
    const dialog = await handyOeffnen(page, '&nurlesen=1');
    await expect(dialog.locator('[data-handy-einrichten]')).toBeDisabled();
  });

  for (const schema of ['light', 'dark'] as const) {
    test(`Bild: Bons vom Handy (${schema})`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: schema });
      const dialog = await handyOeffnen(page);
      await expect(dialog).toHaveScreenshot(`handy-bons-${schema}.png`);
    });
  }

  test('900 px: kein seitliches Überlaufen', async ({ page }) => {
    await page.setViewportSize({ width: 900, height: 900 });
    const dialog = await handyOeffnen(page);
    expect(await dialog.locator('.dialog__inhalt').evaluate((e) => e.scrollWidth - e.clientWidth)).toBeLessThanOrEqual(1);
    await expect(dialog).toHaveScreenshot('handy-bons-900.png');
  });
});
