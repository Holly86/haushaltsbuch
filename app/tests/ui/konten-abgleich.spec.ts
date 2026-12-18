import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffne } from './hilfen';

// Schritt 10 · C · Kontostand mit der Banking-App abgleichen und lokale KI (docs/PLAN-SCHRITT-10.md).
// Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json). Girokonto Lena hat Kontoauszüge und zwei
// Abgleiche (einer passt, einer weicht um 12,00 € ab). `&szenario=abgleich`: Girokonto Tom und das
// Tagesgeld kennen nur Exporte (kein Kontoauszug). `&szenario=ki_lokal`: lokales Modell ohne Kosten.
// Die Vorschau rechnet nicht – sie spielt Fälle ab, die der Kern vorbereitet hat.

async function oeffneKonten(page: Page, zusatz = '') {
  await oeffne(page, `zustand=offen&seite=konten${zusatz}`);
  await page.locator('[data-konto-zeile]').first().waitFor();
}

async function oeffneKonto(page: Page, name: string, zusatz = '') {
  await oeffneKonten(page, zusatz);
  await page.getByRole('button', { name: new RegExp(`^${name}`) }).click();
  await page.locator('[data-abgleich]').waitFor();
  return page.locator('[data-seitenpanel]');
}

function meldung(page: Page) {
  return page.locator('.meldungen .meldung').last();
}

async function ohneUeberlauf(page: Page, was: string) {
  const breite = await page.evaluate(() => [document.documentElement.scrollWidth, window.innerWidth]);
  expect(breite[0], `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(breite[1] ?? 0);
}

async function abgleichen(page: Page, stand: string) {
  const formular = page.locator('[data-abgleich-formular]');
  await formular.getByLabel('Stand laut Banking-App').fill(stand);
  await formular.getByRole('button', { name: 'Stand abgleichen' }).click();
}

test.describe('Beispielhaushalt: Kontoauszüge und Abgleiche nebeneinander', () => {
  test('Konto mit Abweichung: Achtung mit Differenz und Hilfen, kein „Anfangsstand anpassen“', async ({ page }) => {
    const dialog = await oeffneKonto(page, 'Girokonto Lena');
    await expect(dialog.locator('[data-abgleich-belegt]')).toContainText('Belegt bis 31.10.2026 durch Kontoauszug.');
    await expect(dialog.locator('[data-abgleich-belegt]')).toContainText('durch Kontoauszüge belegt');
    const achtung = dialog.locator('[data-abgleich-abweichung="gespeichert"]');
    await expect(achtung).toContainText('Der Stand am 28.11.2026 passt nicht.');
    await expect(achtung).toContainText(
      'Gerechnet 1.108,55 €, laut Banking-App 1.096,55 € – es fehlen Umsätze für zusammen −12,00 € oder ein Umsatz ist doppelt.',
    );
    await expect(achtung).toContainText('Seit dem Kontoauszug bis 31.10.2026: 15 Umsätze bis 28.11.2026.');
    await expect(achtung.locator('[data-kennzahl^="abgleich_differenz:"]')).toHaveText('−12,00 €');
    await expect(achtung).toContainText('Kontoauszüge belegen den Anfangsstand – er bleibt.');
    await expect(achtung.getByRole('button', { name: 'Anfangsstand anpassen' })).toHaveCount(0);
    await expect(achtung.getByRole('button', { name: 'Abgleich vom 28.11.2026 entfernen' })).toBeVisible();

    // Die Liste der Abgleiche ist zugeklappt; auf zeigt sie beide mit ihrem Zustand.
    await dialog.getByRole('button', { name: /Bisherige Abgleiche/ }).click();
    const liste = dialog.locator('[data-abgleich-eintrag]');
    await expect(liste).toHaveCount(2);
    await expect(liste.nth(0)).toContainText('28.11.2026');
    await expect(liste.nth(0)).toContainText('weicht um −12,00 € ab');
    await expect(liste.nth(1)).toContainText('20.10.2026');
    await expect(liste.nth(1)).toContainText('passt');

    // Gleiche Zahl = gleicher Wert, auch im Dialog.
    for (const [name, texte] of Object.entries(await kennzahlen(page))) {
      expect(new Set(texte).size, `Kennzahl ${name}`).toBe(1);
    }
    await page.mouse.move(400, 895);
    await expect(dialog).toHaveScreenshot('konto-abgleich-abweichung.png');
  });

  test('Die Abweichung steht in „Zu erledigen“ und führt zum Konto', async ({ page }) => {
    await oeffne(page, 'zustand=offen&seite=start');
    const aufgabe = page.locator('.aufgabe', { hasText: 'Stand von Girokonto Lena weicht ab' });
    await expect(aufgabe).toBeVisible();
    await aufgabe.locator('.aufgabe__zeile').click();
    await expect(aufgabe).toContainText('Differenz −12,00 €');
    await aufgabe.getByRole('button', { name: /Konto ansehen/ }).click();
    await expect(page.locator('[data-abgleich-abweichung="gespeichert"]')).toBeVisible();
  });

  test('Stand passt: Meldung, belegt bis heute laut Banking-App, Dialog bleibt offen', async ({ page }) => {
    const dialog = await oeffneKonto(page, 'Girokonto Lena');
    await expect(dialog.getByLabel('am (Ende des Tages)')).toHaveValue('30.11.2026');
    await abgleichen(page, '1.046,15');
    await expect(meldung(page)).toContainText('Der Stand von „Girokonto Lena“ passt: 1.046,15 € am 30.11.2026.');
    await expect(meldung(page)).toContainText('Belegt bis 30.11.2026 laut Banking-App.');
    await expect(dialog.locator('[data-abgleich-belegt]')).toContainText('Belegt bis 30.11.2026 laut Banking-App.');
    await expect(dialog.getByLabel('Stand laut Banking-App')).toHaveValue('');
    // Die Kontenliste dahinter zieht nach.
    await page.keyboard.press('Escape');
    await expect(page.locator('[data-konto-zeile]', { hasText: 'Girokonto Lena' })).toContainText(
      'Stand weicht ab · abgeglichen bis 30.11.',
    );
  });

  test('Stand passt nicht: erst zeigen, dann „Später prüfen“ oder „Eingabe ändern“', async ({ page }) => {
    const dialog = await oeffneKonto(page, 'Girokonto Lena');
    await abgleichen(page, '1.000,00');
    const frage = dialog.locator('[data-abgleich-abweichung="frage"]');
    await expect(frage).toContainText('Der Stand am 30.11.2026 passt nicht.');
    await expect(frage.locator('[data-kennzahl^="abgleich_differenz:"]')).toHaveText('−30,00 €');
    await expect(frage.getByRole('button', { name: 'Anfangsstand anpassen' })).toHaveCount(0);
    // Noch nichts gespeichert: „Eingabe ändern“ führt zurück zum Formular mit der Eingabe.
    await frage.getByRole('button', { name: 'Eingabe ändern' }).click();
    await expect(dialog.getByLabel('Stand laut Banking-App')).toHaveValue('1.000,00');
    await expect(page.locator('.meldungen .meldung')).toHaveCount(0);

    await dialog.getByRole('button', { name: 'Stand abgleichen', exact: true }).click();
    await dialog.locator('[data-abgleich-abweichung="frage"]').getByRole('button', { name: 'Später prüfen' }).click();
    await expect(meldung(page)).toContainText('Die Differenz von −30,00 € steht unter „Zu erledigen“');
    await expect(dialog.locator('[data-abgleich-abweichung="gespeichert"]')).toHaveCount(2);
    // … und lässt sich wieder entfernen.
    await dialog.getByRole('button', { name: 'Abgleich vom 30.11.2026 entfernen' }).click();
    await expect(meldung(page)).toContainText('Abgleich für „Girokonto Lena“ vom 30.11.2026');
    await expect(dialog.locator('[data-abgleich-abweichung="gespeichert"]')).toHaveCount(1);
  });

  test('Abgleich entfernen: Achtung und Aufgabe verschwinden', async ({ page }) => {
    const dialog = await oeffneKonto(page, 'Girokonto Lena');
    await dialog.getByRole('button', { name: 'Abgleich vom 28.11.2026 entfernen' }).click();
    await expect(meldung(page)).toContainText('Abgleich für „Girokonto Lena“ vom 28.11.2026 (1.096,55 €) entfernt.');
    await expect(dialog.locator('[data-abgleich-abweichung]')).toHaveCount(0);
    await page.keyboard.press('Escape');
    await page.getByRole('navigation', { name: 'Bereiche' }).getByRole('button', { name: /^Start/ }).click();
    await expect(page.locator('.aufgabe').first()).toBeVisible();
    await expect(page.locator('.aufgabe', { hasText: 'Stand von Girokonto Lena weicht ab' })).toHaveCount(0);
  });

  test('Eingabe wird geprüft; Konto „von Hand“ hat keinen Abgleich', async ({ page }) => {
    const dialog = await oeffneKonto(page, 'Girokonto Lena');
    await dialog.getByRole('button', { name: 'Stand abgleichen', exact: true }).click();
    await expect(dialog.getByRole('alert')).toHaveText('Bitte den Stand laut Banking-App eintragen, z. B. 1.250,00.');
    await abgleichen(page, 'zehn');
    await expect(dialog.getByRole('alert')).toContainText('ist kein gültiger Betrag');
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: /^Bargeld/ }).click();
    await expect(page.locator('[data-seitenpanel]')).toContainText('Wie gerechnet?');
    await expect(page.locator('[data-abgleich]')).toHaveCount(0);
  });

  test('nur zum Ansehen geöffnet: kein Abgleich möglich', async ({ page }) => {
    const dialog = await oeffneKonto(page, 'Girokonto Lena', '&nurlesen=1');
    await expect(dialog.getByRole('button', { name: 'Stand abgleichen', exact: true })).toBeDisabled();
    await expect(dialog.getByRole('button', { name: 'Abgleich vom 28.11.2026 entfernen' })).toBeDisabled();
  });
});

test.describe('Szenario: Konten nur mit Exporten', () => {
  // Nacharbeiten zu Schritt 10: Die Erinnerung kommt, sobald das Konto „vorläufig“ wird – nicht erst zehn Tage später.
  // Das Tagesgeld ist am 31.10. abgeglichen; am 30.11. sind das 30 Tage (Frist 20).
  test('„Wieder abgleichen“ steht da, sobald der Stand vorläufig ist', async ({ page }) => {
    await oeffne(page, 'zustand=offen&seite=start&szenario=abgleich');
    await page.getByRole('button', { name: /^Alle \d+ zeigen/ }).click();
    const aufgabe = page.locator('.aufgabe', { hasText: 'Stand von Tagesgeld wieder abgleichen' });
    await expect(aufgabe).toBeVisible();
    await aufgabe.locator('.aufgabe__zeile').click();
    await expect(aufgabe).toContainText('vom 31.10.2026 (30 Tage her); der Stand gilt deshalb als vorläufig');
    await expect(aufgabe.getByRole('button', { name: 'Ist in Ordnung' })).toBeVisible();
    // Dasselbe Konto trägt in der Kontenliste das Zeichen „vorläufig“ – Zeichen und Erinnerung gehen zusammen.
    await oeffneKonten(page, '&szenario=abgleich');
    await expect(page.locator('[data-konto-zeile]', { hasText: 'Tagesgeld' })).toContainText('vorläufig');
  });

  test('Aufgabe „Stand abgleichen“, erster Abgleich rechnet den Anfangsstand zurück', async ({ page }) => {
    await oeffne(page, 'zustand=offen&seite=start&szenario=abgleich');
    const aufgabe = page.locator('.aufgabe', { hasText: 'Stand von Girokonto Tom abgleichen' });
    await page.getByRole('button', { name: /^Alle \d+ zeigen/ }).click();
    await expect(aufgabe).toBeVisible();
    await expect(page.locator('.aufgabe', { hasText: 'Kontoauszug für Girokonto Tom fehlt' })).toHaveCount(0);
    await aufgabe.locator('.aufgabe__zeile').click();
    await aufgabe.getByRole('button', { name: /Konto ansehen/ }).click();

    const dialog = page.locator('[data-seitenpanel]');
    await dialog.locator('[data-abgleich]').waitFor();
    await expect(dialog.locator('[data-abgleich-belegt]')).toContainText('Noch kein Nachweis.');
    await expect(dialog.locator('[data-abgleich-belegt]')).toContainText(
      'Anfangsstand 0,00 € am 30.09.2026 – noch nicht belegt.',
    );
    await page.mouse.move(400, 895);
    await expect(dialog).toHaveScreenshot('konto-abgleich-erster.png');

    await abgleichen(page, '612,40');
    await expect(meldung(page)).toContainText(
      'Abgleich für „Girokonto Tom“ gespeichert: 612,40 € am 30.11.2026. Der Anfangsstand ist daraus zurückgerechnet (488,95 €).',
    );
    await expect(dialog.locator('[data-abgleich-belegt]')).toContainText('Belegt bis 30.11.2026 laut Banking-App.');
    await expect(dialog.locator(`[data-kennzahl^="kontostand:"]`).first()).toHaveText('612,40 €');
    // Der Rechenweg des Anfangsstands: Stand laut Banking-App, minus Umsätze, ergibt Anfangsstand.
    await dialog.getByRole('button', { name: /Anfangsstand – wie zurückgerechnet/ }).click();
    const anfang = dialog.locator('[data-abgleich-anfang]');
    await expect(anfang).toContainText('Stand laut Banking-App am 30.11.2026');
    await expect(anfang).toContainText(/minus \d+ Umsätze bis 30\.11\.2026/);
    await expect(anfang.locator('[data-kennzahl^="anfangsstand:"]').first()).toHaveText('488,95 €');
    await expect(dialog).toContainText('zurückgerechnet aus dem Stand laut Banking-App am 30.11.2026');
    await page.mouse.move(400, 895);
    await expect(dialog).toHaveScreenshot('konto-abgleich-zurueckgerechnet.png');

    // Die Aufgabe ist weg; das Konto ist in der Liste belegt.
    await page.keyboard.press('Escape');
    await expect(page.locator('[data-konto-zeile]', { hasText: 'Girokonto Tom' })).toContainText(
      'abgeglichen bis 30.11.',
    );
    await page.getByRole('navigation', { name: 'Bereiche' }).getByRole('button', { name: /^Start/ }).click();
    await expect(page.locator('.aufgabe').first()).toBeVisible();
    await expect(page.locator('.aufgabe', { hasText: 'Stand von Girokonto Tom abgleichen' })).toHaveCount(0);
  });

  test('Abweichung ohne Kontoauszug: Hilfen und „Anfangsstand anpassen“', async ({ page }) => {
    const dialog = await oeffneKonto(page, 'Tagesgeld', '&szenario=abgleich');
    await expect(dialog.locator('[data-abgleich-belegt]')).toContainText('Belegt bis 31.10.2026 laut Banking-App.');
    await abgleichen(page, '4.520,00');
    const frage = dialog.locator('[data-abgleich-abweichung="frage"]');
    await expect(frage).toContainText(
      'Gerechnet 4.500,00 €, laut Banking-App 4.520,00 € – es fehlen Umsätze für zusammen +20,00 € oder ein Umsatz ist doppelt.',
    );
    await expect(frage).toContainText('Seit dem passenden Abgleich vom 31.10.2026: 2 Umsätze bis 30.11.2026.');
    await expect(frage.locator('[data-abgleich-kandidat="luecke"]')).toHaveText(
      'Keine Umsätze vom 01.11.2026 bis 16.11.2026 (16 Tage) – fehlt hier ein Export?',
    );
    await expect(frage).toContainText('setzt den Anfangsstand von 3.665,00 € auf 3.685,00 €');
    await frage.getByRole('button', { name: 'Eingabe ändern' }).scrollIntoViewIfNeeded();
    await page.mouse.move(400, 895);
    await expect(dialog).toHaveScreenshot('konto-abgleich-frage.png');

    await frage.getByRole('button', { name: 'Anfangsstand anpassen' }).click();
    await expect(meldung(page)).toContainText('Anfangsstand von „Tagesgeld“ angepasst: 3.685,00 € statt 3.665,00 €.');
    await expect(dialog.locator('[data-abgleich-abweichung]')).toHaveCount(0);
    await dialog.getByRole('button', { name: /Bisherige Abgleiche/ }).click();
    await expect(dialog.locator('[data-abgleich-eintrag]').nth(1)).toContainText('überholt');
  });

  test('später prüfen, dann am gespeicherten Abgleich anpassen', async ({ page }) => {
    const dialog = await oeffneKonto(page, 'Tagesgeld', '&szenario=abgleich');
    await abgleichen(page, '4.520,00');
    await dialog.getByRole('button', { name: 'Später prüfen' }).click();
    const achtung = dialog.locator('[data-abgleich-abweichung="gespeichert"]');
    await expect(achtung).toBeVisible();
    await achtung.getByRole('button', { name: 'Anfangsstand anpassen' }).click();
    await expect(meldung(page)).toContainText('Anfangsstand von „Tagesgeld“ angepasst');
    await expect(dialog.locator('[data-abgleich-abweichung]')).toHaveCount(0);
  });

  test('dunkel und 900 px: ohne seitliches Überlaufen', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.setViewportSize({ width: 900, height: 900 });
    const dialog = await oeffneKonto(page, 'Tagesgeld', '&szenario=abgleich');
    await abgleichen(page, '4.520,00');
    await dialog.locator('[data-abgleich-abweichung="frage"]').waitFor();
    await ohneUeberlauf(page, 'Abgleich bei 900 px');
    await dialog.getByRole('button', { name: 'Eingabe ändern' }).scrollIntoViewIfNeeded();
    await page.mouse.move(400, 895);
    await expect(dialog).toHaveScreenshot('konto-abgleich-frage-dunkel-900px.png');
  });

  test('Kontenliste: Nachweis fehlt, abgeglichen, Kontoauszug', async ({ page }) => {
    await oeffneKonten(page, '&szenario=abgleich');
    await expect(page.locator('[data-konto-zeile]', { hasText: 'Girokonto Tom' })).toContainText('Nachweis fehlt');
    await expect(page.locator('[data-konto-zeile]', { hasText: 'Tagesgeld' })).toContainText(
      'vorläufig · abgeglichen bis 31.10.',
    );
    // Schritt 10 · A: Kurzinfo am Zeichen; die Abhilfe („Stand abgleichen“) steht im Dialog des Kontos.
    await expect(page.locator('[data-konto-zeile]', { hasText: 'Girokonto Tom' }).locator('[data-vorlaeufig]')).toHaveAttribute(
      'title',
      'Noch kein Kontoauszug und kein Abgleich als Nachweis.',
    );
    await page.mouse.move(400, 895);
    await expect(page).toHaveScreenshot('konten-abgleich-liste.png', { fullPage: true });
  });
});

test.describe('Konto anlegen mit „Stand heute laut Bank“', () => {
  test('bevorzugter Weg; der Anfangsstand an einem früheren Tag bleibt möglich', async ({ page }) => {
    await oeffneKonten(page);
    await page.getByRole('button', { name: '+ Konto hinzufügen' }).click();
    const dialog = page.getByRole('dialog', { name: 'Neu: Konto' });
    await expect(dialog.getByRole('radio', { name: 'Stand heute laut Bank' })).toBeChecked();
    await expect(dialog.getByRole('textbox', { name: 'Anfangsdatum' })).toHaveCount(0);
    // Erst die übrigen Felder, dann der Stand: ohne Namen kommt die Meldung zum Namen.
    await dialog.getByRole('button', { name: 'Konto anlegen' }).click();
    await expect(dialog.getByRole('alert')).toHaveText('Das Konto braucht einen Namen.');
    await dialog.getByRole('textbox', { name: 'Name' }).fill('Sparkonto Lena');
    await page.mouse.move(400, 895);
    await expect(dialog).toHaveScreenshot('konto-anlegen-stand-heute.png');

    // Der zweite Weg zeigt die bisherigen Felder.
    await dialog.getByRole('radio', { name: 'Anfangsstand an einem früheren Tag' }).check();
    await expect(dialog.getByRole('textbox', { name: 'Anfangsdatum' })).toHaveValue('30.11.2026');
    await expect(dialog.getByLabel('Anfangssaldo')).toBeVisible();
    await dialog.getByRole('radio', { name: 'Stand heute laut Bank' }).check();

    await dialog.locator('[data-feld="stand-heute"]').fill('viel');
    await dialog.getByRole('button', { name: 'Konto anlegen' }).click();
    await expect(dialog.getByRole('alert')).toContainText('Stand heute laut Bank: „viel“ ist kein gültiger Betrag.');
    await dialog.locator('[data-feld="stand-heute"]').fill('1.250,00');
    await dialog.getByRole('button', { name: 'Konto anlegen' }).click();
    await expect(dialog).toHaveCount(0);
    await expect(meldung(page)).toContainText('Konto „Sparkonto Lena“ angelegt.');
    await expect(meldung(page)).toContainText('Stand heute laut Bank: 1.250,00 € – belegt bis 30.11.2026.');
  });

  test('ohne Stand (noch unbekannt) beginnt das Konto wie bisher mit 0,00 €', async ({ page }) => {
    await oeffneKonten(page);
    await page.getByRole('button', { name: '+ Konto hinzufügen' }).click();
    const dialog = page.getByRole('dialog', { name: 'Neu: Konto' });
    await dialog.getByRole('textbox', { name: 'Name' }).fill('Sparkonto Tom');
    await dialog.getByRole('button', { name: 'Konto anlegen' }).click();
    await expect(dialog).toHaveCount(0);
    await expect(meldung(page)).toHaveText(/Konto „Sparkonto Tom“ angelegt\.(?! Stand heute)/);
  });
});

test.describe('Lokale KI: ohne Kosten', () => {
  test('keine Kostenanzeige, kein Budget, automatisch nach dem Einlesen', async ({ page }) => {
    await oeffne(page, 'zustand=offen&seite=ki&szenario=ki_lokal');
    await expect(page.locator('[data-ki-kostenlos]').first()).toBeVisible();
    await expect(page.locator('[data-kennzahl="ki_kosten_monat"]')).toHaveCount(0);
    await expect(page.locator('main')).toContainText('automatisch (kostenloses Modell)');
    await expect(page.locator('main')).not.toContainText('Anbieter mit Kosten');
    await expect(page.locator('main')).not.toContainText('Monatsbudget ist erreicht');
    await page.mouse.move(400, 895);
    await expect(page).toHaveScreenshot('ki-lokal-ohne-kosten.png', { fullPage: true });
  });

  test('Anbindung: lokales Modell, keine Kosten', async ({ page }) => {
    await oeffne(page, 'zustand=offen&seite=ki&reiter=anbindungen&szenario=ki_lokal');
    const main = page.locator('main');
    await expect(main.locator('[data-ki-art]')).toContainText('Lokales Modell (auf diesem PC oder im eigenen Netz)');
    await expect(main.locator('strong[data-ki-kostenlos]')).toHaveText('keine Kosten');
    await expect(main).toContainText('Ein lokales Modell kostet nichts; das Budget gilt nicht.');
    await expect(main.locator('[data-kennzahl="ki_kosten_monat"]')).toHaveCount(0);
    await expect(main.locator('[data-ki-schluessel]')).toHaveText('nicht nötig (lokales Modell)');
  });

  test('Beispiel-KI (Anbieter im Internet) zeigt Kosten wie bisher', async ({ page }) => {
    await oeffne(page, 'zustand=offen&seite=ki&reiter=anbindungen');
    await expect(page.locator('main [data-kennzahl="ki_kosten_monat"]').first()).toBeVisible();
    await expect(page.locator('main [data-ki-kostenlos]')).toHaveCount(0);
  });
});
