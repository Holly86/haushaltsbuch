import { expect, test, type Page } from '@playwright/test';
import { gruppeOeffnen, kennzahlen, oeffne, oeffneSeite, unterseite } from './hilfen';

// T4 · Fremdwährung, Bank, Suche. Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json).
// Der Beispielhaushalt führt nur Euro; mit `&fremdwaehrung=mit|ohne|alt` zeigt die Vorschau
// zusätzlich ein erfundenes Konto in US-Dollar, das der Kern in einem verworfenen Schritt
// gerechnet hat. Banken und der PSD2-Dienst werden nur nachgespielt.

async function oeffneMit(page: Page, seite: string, zusatz: string) {
  await oeffne(page, `zustand=offen&seite=${seite}&${zusatz}`);
  await page.locator('.datenstand').waitFor();
}

/** V3: Bankabruf, Paperless und Ordner stehen im Eingang im Abschnitt „Quellen“ – aufklappen. */
async function quellenOeffnen(page: Page) {
  const knopf = page.locator('[data-quellen] .abschnitt__knopf');
  await knopf.waitFor();
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
}

async function oeffneReisekonto(page: Page, variante: string) {
  await oeffneMit(page, 'konten', `fremdwaehrung=${variante}`);
  await page.getByRole('button', { name: /^Reisekonto US-Dollar/ }).click();
  await page.locator('[data-kurse]').waitFor();
}

async function ohneUeberlauf(page: Page, was: string) {
  const breite = await page.evaluate(() => [document.documentElement.scrollWidth, window.innerWidth]);
  expect(breite[0], `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(breite[1] ?? 0);
}

async function zumTanDialog(page: Page, art: string) {
  // Produktnummer unter System › Anbindungen › Bank, dann das TAN-Verfahren im Konto-Dialog.
  await oeffneMit(page, 'ki&reiter=bank', `tan=${art}`);
  const bank = page.locator('[data-anbindung="bank"]');
  await bank.getByRole('button', { name: /^Eintragen FinTS-Produktnummer/ }).click();
  const nummer = page.getByRole('dialog', { name: 'FinTS-Produktnummer' });
  await nummer.getByLabel('FinTS-Produktnummer (für alle Konten)').fill('ERFUNDEN0001');
  await nummer.getByRole('button', { name: 'Produktnummer speichern' }).click();
  await expect(bank.locator('[data-meldung="gut"]')).toHaveText('Produktnummer gespeichert.');
  await unterseite(page, 'Konten und Banken').click();
  await page.getByRole('button', { name: /^Gemeinschaftskonto/ }).first().click();
  const panel = page.locator('[data-bankzugang="1"]');
  // R1: Der Bankzugang ist ein aufklappbarer Abschnitt; eingerichtet ist er zu.
  const auf = panel.locator('.abschnitt__knopf');
  if ((await auf.getAttribute('aria-expanded')) !== 'true') await auf.click();
  await panel.getByRole('button', { name: 'Ändern', exact: true }).last().click();
  await panel.getByLabel('TAN-Verfahren').selectOption({ label: 'SMS-TAN' });
  await panel.getByRole('button', { name: 'Bankzugang speichern' }).click();
  await expect(panel.locator('[data-meldung="gut"]')).toContainText('gespeichert');

  // Der Konto-Dialog ist modal: erst schließen, dann in die Seitenleiste.
  await page.keyboard.press('Escape');
  await page.getByRole('navigation', { name: 'Bereiche' }).getByRole('button', { name: 'Eingang' }).click();
  await page.locator('[data-bankabruf]').waitFor();
  await page.getByRole('button', { name: 'Umsätze abrufen' }).click();
  await page.getByRole('dialog', { name: 'PIN für Musterbank' }).getByLabel('PIN fürs Online-Banking').fill('12345');
  await page.keyboard.press('Enter');
  const tan = page.getByRole('dialog', { name: 'TAN für Musterbank' });
  await expect(tan).toBeVisible();
  return tan;
}

async function suche(page: Page, text: string) {
  await page.keyboard.press('Control+k');
  await page.getByRole('combobox', { name: 'Suchbegriff' }).fill(text);
  await page.locator('.suche__treffer').first().waitFor();
}

test.describe('Bildvergleich Fremdwährung, TAN-Grafik, PSD2-Abruf, Suche', () => {
  test('konto-fremdwaehrung', async ({ page }) => {
    await oeffneReisekonto(page, 'mit');
    await page.mouse.move(400, 895);
    await expect(page).toHaveScreenshot('konto-fremdwaehrung.png', { fullPage: true });
  });

  test('konto-fremdwaehrung-dunkel-900px', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.setViewportSize({ width: 900, height: 900 });
    await oeffneReisekonto(page, 'alt');
    await ohneUeberlauf(page, 'Konto in Fremdwährung bei 900 px');
    await page.mouse.move(400, 895);
    await expect(page.locator('[data-seitenpanel]')).toHaveScreenshot('konto-fremdwaehrung-dunkel-900px.png');
  });

  test('kurs-eintragen', async ({ page }) => {
    await oeffneReisekonto(page, 'ohne');
    await page.getByRole('button', { name: 'Kurs eintragen' }).click();
    const formular = page.locator('[data-kurs-formular]');
    await formular.getByPlaceholder('z. B. 1,0870').fill('1,0810');
    await formular.getByPlaceholder('z. B. EZB-Referenzkurs').fill('EZB-Referenzkurs');
    await page.mouse.move(400, 895);
    await expect(page.locator('[data-seitenpanel]')).toHaveScreenshot('kurs-eintragen.png');
  });

  test('start-fremdwaehrung-rechenweg', async ({ page }) => {
    await oeffneMit(page, 'start', 'fremdwaehrung=mit');
    // Der Wert der Kachel ist selbst der Knopf zum Rechenweg.
  await page.getByRole('button', { name: /^Auf allen Konten: .* – Wie gerechnet\?$/ }).click();
    await page.mouse.move(400, 895);
    await expect(page.locator('[data-seitenpanel]')).toHaveScreenshot('start-fremdwaehrung-rechenweg.png');
  });

  test('tan-grafik', async ({ page }) => {
    const tan = await zumTanDialog(page, 'bild');
    await expect(tan.locator('[data-tan-grafik]')).toBeVisible();
    await page.mouse.move(700, 5);
    await expect(tan).toHaveScreenshot('tan-grafik.png');
  });

  test('bankabruf-karte-psd2', async ({ page }) => {
    await oeffneMit(page, 'eingang', 'psd2=verbunden');
    await quellenOeffnen(page);
    await page.locator('[data-abruf-weg="psd2"]').waitFor();
    await page.mouse.move(700, 5);
    await expect(page.locator('[data-bankabruf]')).toHaveScreenshot('bankabruf-karte-psd2.png');
  });

  test('suche-steuern', async ({ page }) => {
    await oeffneSeite(page, 'start');
    await suche(page, 'beispiel');
    await expect(page.locator('.suche__gruppe')).toContainText(['Rechnungen', 'Steuerfälle']);
    // Zu den neuen Gruppen blättern, damit sie im Bild stehen.
    await page.locator('.suche__gruppe', { hasText: 'Steuerfälle' }).scrollIntoViewIfNeeded();
    await page.mouse.move(5, 5);
    await expect(page.locator('[data-suche]')).toHaveScreenshot('suche-steuern.png');
  });
});

test('Konto in Fremdwährung: Stand in US-Dollar, Gegenwert in Euro mit Kurs, Datum und Quelle', async ({ page }) => {
  await oeffneReisekonto(page, 'mit');
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.locator('.seitenpanel__gross [data-kennzahl^="kontostand:"]')).toHaveText('250,00 USD');
  const kurse = page.locator('[data-kurse]');
  await expect(kurse.locator('[data-kurs-zustand]')).toHaveText('Kurs vom 27.11.2026');
  await expect(kurse.locator('.rechenweg')).toContainText('Stand am 30.11.2026 in USD');
  await expect(kurse.locator('.rechenweg')).toContainText(
    'umgerechnet mit 1 USD = 0,919963 € (Kurs vom 27.11.2026, EZB-Referenzkurs), auf ganze Cent gerundet',
  );
  await expect(kurse.locator('[data-kurs]').first()).toContainText('1 € = 1,0870 USD');
  await expect(kurse.locator('[data-kurs]').first()).toContainText('gilt heute');
  // Dieselbe Zahl in der Liste, im Panel und im Rechenweg.
  const zahlen = await kennzahlen(page);
  const gegenwert = Object.entries(zahlen).find(([name]) => name.startsWith('gegenwert:'))?.[1] ?? [];
  expect(gegenwert.length).toBeGreaterThanOrEqual(3);
  expect(new Set(gegenwert).size).toBe(1);
  expect(gegenwert[0]).toBe('229,99 €');
  // Die Summe zählt das Konto mit und sagt es.
  await expect(page.locator('.tabelle__summe [data-kennzahl]')).toHaveText('8.341,19 €');
  await expect(page.locator('[data-summe-hinweis]')).toHaveText('mit 1 Konto in USD (umgerechnet)');
});

test('Start und Konten zeigen dieselbe Summe; der Rechenweg nennt Kurs, Datum und Quelle', async ({ page }) => {
  await oeffneMit(page, 'start', 'fremdwaehrung=mit');
  await page.locator('[data-kennzahl]').first().waitFor();
  const start = await kennzahlen(page);
  expect(start['auf_allen_konten']?.[0]).toBe('8.341,19 €');
  // Der Wert der Kachel ist selbst der Knopf zum Rechenweg.
  await page.getByRole('button', { name: /^Auf allen Konten: .* – Wie gerechnet\?$/ }).click();
  await expect(page.locator('[data-seitenpanel] .rechenweg')).toContainText(
    'Reisekonto US-Dollar: 250,00 USD × 0,919963 € (Kurs vom 27.11.2026, EZB-Referenzkurs)',
  );
  await page.keyboard.press('Escape');
  await gruppeOeffnen(page, 'geld');
  await unterseite(page, 'Konten').click();
  await expect(page.locator('.tabelle__summe [data-kennzahl]')).toHaveText('8.341,19 €');
});

test('ohne Kurs: ehrlich nicht umgerechnet; alter Kurs: vorläufig', async ({ page }) => {
  await oeffneReisekonto(page, 'ohne');
  const kurse = page.locator('[data-kurse]');
  await expect(kurse.locator('[data-kurs-fehlt]')).toHaveText('nicht umgerechnet');
  await expect(kurse.locator('[data-kurs-zustand]')).toHaveText('Kurs fehlt');
  await expect(kurse).toContainText('lieber eine Lücke als eine geschätzte Zahl');
  await expect(kurse.locator('[data-kennzahl]')).toHaveCount(0);
  await expect(page.locator('.tabelle__summe [data-kennzahl]')).toHaveText('8.111,20 €');
  await expect(page.locator('[data-summe-hinweis]')).toHaveText('ohne 1 Konto in USD (nicht umgerechnet)');
  await expect(page.getByRole('button', { name: /^Reisekonto US-Dollar/ })).toContainText('kein Kurs');

  await oeffneReisekonto(page, 'alt');
  await expect(page.locator('[data-kurs-zustand]')).toHaveText('vorläufig · Kurs vom 10.11.2026');
  await expect(page.locator('[data-kurse]')).toContainText('Der Kurs ist älter als 7 Tage');
  await expect(page.locator('[data-summe-hinweis]')).toContainText('vorläufig: Kurs für USD vom 10.11.2026 ist älter als 7 Tage');
  await expect(page.getByRole('button', { name: /^Reisekonto US-Dollar/ })).toContainText('vorläufig');
});

test('Kurs eintragen im Seitenpanel: Prüfung als Satz, danach zählt das Konto mit', async ({ page }) => {
  await oeffneReisekonto(page, 'ohne');
  await page.getByRole('button', { name: 'Kurs eintragen' }).click();
  const formular = page.locator('[data-kurs-formular]');
  await expect(formular.getByPlaceholder('z. B. 1,0870')).toBeFocused();
  await expect(formular.getByLabel('Tag, an dem er galt')).toHaveValue('30.11.2026');
  // Die Liste der Konten bleibt daneben sichtbar.
  await expect(page.getByRole('button', { name: /^Gemeinschaftskonto/ })).toBeVisible();
  await formular.getByPlaceholder('z. B. 1,0870').fill('1,0810');
  await formular.getByRole('button', { name: 'Kurs speichern' }).click();
  await expect(formular.getByRole('alert')).toContainText('woher der Kurs stammt');
  await formular.getByPlaceholder('z. B. EZB-Referenzkurs').fill('EZB-Referenzkurs');
  await page.keyboard.press('Enter');
  const kurse = page.locator('[data-kurse]');
  await expect(kurse.locator('[data-meldung="gut"]')).toContainText('Kurs für USD am 30.11.2026 eingetragen');
  await expect(page.locator('[data-kurs-formular]')).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Kurs eintragen' })).toBeFocused();
  await expect(kurse.locator('[data-kurs-zustand]')).toHaveText('Kurs vom 30.11.2026');
  await expect(page.locator('.tabelle__summe [data-kennzahl]')).toHaveText('8.342,45 €');
  // Entfernen: wieder ehrlich ohne Kurs.
  await kurse.getByRole('button', { name: 'Kurs vom 30.11.2026 entfernen' }).click();
  await expect(kurse.locator('[data-kurs-zustand]')).toHaveText('Kurs fehlt');
  await expect(page.locator('.tabelle__summe [data-kennzahl]')).toHaveText('8.111,20 €');
});

test('Beispielhaushalt in Euro: kein Abschnitt „In Euro“, Summe unverändert', async ({ page }) => {
  await oeffneSeite(page, 'konten');
  await page.getByRole('button', { name: /^Gemeinschaftskonto/ }).click();
  await page.locator('[data-seitenpanel]').waitFor();
  await expect(page.locator('[data-kurse]')).toHaveCount(0);
  await expect(page.locator('.tabelle__summe [data-kennzahl]')).toHaveText('8.111,20 €');
  await expect(page.locator('[data-summe-hinweis]')).toHaveText('');
});

test('TAN-Dialog zeigt die Grafik der Bank; die TAN lässt sich danach eingeben', async ({ page }) => {
  const tan = await zumTanDialog(page, 'bild');
  const bild = tan.locator('[data-tan-grafik]');
  await expect(bild).toHaveAttribute('src', /^data:image\/png;base64,/);
  await expect(bild).toHaveAttribute('alt', 'Grafik der Bank zum Scannen mit der TAN-App');
  expect(await bild.evaluate((b: HTMLImageElement) => b.complete && b.naturalWidth > 0)).toBe(true);
  await expect(tan.getByLabel('TAN')).toBeFocused();
  await tan.getByLabel('TAN').fill('123456');
  await page.keyboard.press('Enter');
  // Die TAN wurde angenommen: Es geht mit der nächsten Anmeldung weiter.
  await expect(page.getByRole('dialog', { name: 'TAN für Musterbank' })).toHaveCount(0);
  await expect(page.getByRole('dialog', { name: 'PIN für DKB' })).toBeVisible();
});

test('chipTAN mit Flickercode: ehrlicher Satz statt leerem Dialog', async ({ page }) => {
  const tan = await zumTanDialog(page, 'flicker');
  await expect(tan.locator('[data-tan-hinweis]')).toContainText(
    'Dieses Verfahren zeigt das Programm noch nicht – bitte ein anderes TAN-Verfahren wählen',
  );
  await expect(tan.locator('[data-tan-grafik]')).toHaveCount(0);
});

test('PSD2-Konto steht in der Karte „Umsätze abrufen“ und wird dort abgerufen', async ({ page }) => {
  await oeffneMit(page, 'eingang', 'psd2=verbunden');
  await quellenOeffnen(page);
  const karte = page.locator('[data-bankabruf]');
  const zeile = karte.locator('[data-abruf-weg="psd2"]');
  await expect(zeile).toContainText('über PSD2-Dienst');
  await expect(zeile).toContainText('verbunden');
  await expect(zeile).toContainText('Zuletzt abgerufen am 30.11.2026');
  await expect(zeile).toContainText('stimmt mit dem Haushaltsbuch überein');
  // Der Eingang zeigt nur fertige Sätze, keine Kennzahlen.
  await expect(karte.locator('[data-kennzahl]')).toHaveCount(0);
  // Ohne FinTS-Produktnummer läuft der Knopf nur über den PSD2-Dienst – ohne PIN-Dialog.
  await karte.getByRole('button', { name: 'Umsätze abrufen' }).click();
  await expect(karte.locator('[data-abruf-ergebnis="psd2"]')).toContainText('Vorschau');
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('PSD2 im Konto eingerichtet: Zeile erscheint im Eingang, noch nicht fertige führen zur Einrichtung', async ({ page }) => {
  await oeffneSeite(page, 'einstellungen');
  await unterseite(page, 'Konten und Banken').click();
  await page.getByRole('button', { name: /^Tagesgeld/ }).first().click();
  const psd2 = page.locator('[data-psd2]');
  await psd2.getByLabel('Umsätze für dieses Konto über einen PSD2-Dienst abrufen').click();
  await expect(psd2).toHaveAttribute('data-psd2', 'dienst_fehlt');

  // Der Konto-Dialog ist modal: erst schließen, dann in die Seitenleiste.
  await page.keyboard.press('Escape');
  await page.getByRole('navigation', { name: 'Bereiche' }).getByRole('button', { name: 'Eingang' }).click();
  await quellenOeffnen(page);
  const zeile = page.locator('[data-bankabruf] [data-abruf-weg="psd2"]');
  await expect(zeile).toContainText('Tagesgeld');
  await expect(zeile).toContainText('Angaben fehlen');
  await zeile.getByRole('button', { name: 'PSD2 einrichten →' }).click();
  await expect(page.locator('[data-psd2]')).toBeVisible();
});

test('Suche findet Betrieb, Rechnung, Steuerfall und Nebenkostenabrechnung und springt hin', async ({ page }) => {
  await oeffneSeite(page, 'start');
  await suche(page, 'Grafikdesign');
  await expect(page.locator('.suche__gruppe')).toContainText(['Betriebe']);
  await page.getByRole('option', { name: /^Grafikdesign.*Betrieb von Lena/ }).click();
  await expect(unterseite(page, 'Betriebe')).toHaveAttribute('aria-current', 'page');
  // Der Betrieb steht als Auswahl in der Kopfleiste.
  await expect(page.locator('[data-betrieb-wahl] option:checked')).toContainText('Grafikdesign');

  await suche(page, 're2026014');
  await expect(page.locator('.suche__gruppe')).toHaveText(['Rechnungen']);
  await expect(page.locator('.suche__treffer').first()).toContainText('Agentur Nordlicht · RE-2026-014');
  await expect(page.locator('.suche__treffer').first()).toContainText('1.190,00 €');
  await page.keyboard.press('Escape');

  await suche(page, 'Elektro Brandt');
  await page.getByRole('option', { name: /Elektro Brandt GmbH.*Steuermappe Tom 2026/ }).click();
  await expect(unterseite(page, 'Steuermappe')).toHaveAttribute('aria-current', 'page');
  await expect(page.locator('[data-seitenpanel]')).toContainText('Elektro Brandt GmbH');

  await suche(page, 'Musterwohnen');
  await page.getByRole('option', { name: /Musterwohnen GmbH.*Nebenkostenabrechnung/ }).click();
  await expect(unterseite(page, 'Nebenkosten')).toHaveAttribute('aria-current', 'page');
  await expect(page.locator('[data-seitenpanel]')).toContainText('Musterwohnen');
});

test('Steuermappe: fehlender Betrag heißt „fehlt“ – auch in der Übergabe an WISO', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=steuern&reiter=steuermappe');
  await page.locator('.datenstand').waitFor();
  await page.locator('#kopf-kontext').getByLabel('Person').selectOption({ label: 'Lena' });
  const summe = page.locator('[data-kennzahl$=":2026:handwerker"]').first();
  await expect(summe).toHaveText('fehlt');
  await expect(page.locator('main')).toContainText('vorläufig');
  const schluessel = await summe.getAttribute('data-kennzahl');
  await unterseite(page, 'Übergabe an WISO').click();
  // Die Teile der Übergabe sind aufklappbar: alle öffnen.
  const zu = page.locator('main .abschnitt__knopf[aria-expanded="false"]');
  await page.locator('main .abschnitt__knopf').first().waitFor();
  while ((await zu.count()) > 0) await zu.first().click();
  await expect(page.locator(`[data-kennzahl="${schluessel}"]`).first()).toHaveText('fehlt');
});
