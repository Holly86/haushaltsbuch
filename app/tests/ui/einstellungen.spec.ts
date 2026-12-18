import { expect, test, type Page } from '@playwright/test';
import { oeffne, unterseite } from './hilfen';

// T1 · Einstellungen › Haushalt, Berechnung, Darstellung. Daten: Beispielhaushalt aus dem Kern
// (vorschau-daten.json). Geändert sind im Beispiel „Kontoauszug fehlt nach“ (28 statt 35 Tage) und
// „Steuermappe: an das Vorjahr erinnern ab“ (Februar statt Januar).

async function oeffneReiter(page: Page, reiter: string) {
  await oeffne(page, `zustand=offen&seite=einstellungen&reiter=${reiter}`);
  await page.locator('.datenstand').waitFor();
  if (reiter === 'berechnung') await page.locator('[data-einstellung]').first().waitFor();
  if (reiter === 'haushalt') await page.locator('[data-person]').first().waitFor();
  if (reiter === 'darstellung') await page.locator('[data-darstellung]').first().waitFor();
}

function zeile(page: Page, schluessel: string) {
  return page.locator(`[data-einstellung="${schluessel}"]`);
}

/** V6: Gruppen unter Berechnung sind aufklappbare Abschnitte; nur die erste ist anfangs offen. */
async function gruppeAuf(page: Page, kennung: string) {
  const knopf = page.locator(`[data-es-gruppe="${kennung}"] > .abschnitt__kopf > .abschnitt__knopf`);
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
}

async function anderswoAuf(page: Page) {
  const knopf = page.getByRole('region', { name: 'An ihrem eigenen Ort eingestellt' }).locator('.abschnitt__knopf');
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
}

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

test.describe('Bildvergleich Einstellungen', () => {
  test('einstellungen-berechnung', async ({ page }) => {
    await oeffneReiter(page, 'berechnung');
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('einstellungen-berechnung.png', { fullPage: true });
  });

  test('einstellungen-berechnung-panel', async ({ page }) => {
    await oeffneReiter(page, 'berechnung');
    await zeile(page, 'rechnen.mindestreserve_cent').click();
    await page.locator('[data-seitenpanel]').waitFor();
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('einstellungen-berechnung-panel.png');
  });

  test('einstellungen-haushalt', async ({ page }) => {
    await oeffneReiter(page, 'haushalt');
    await page.locator('[data-person="2"]').click();
    await page.locator('[data-seitenpanel]').waitFor();
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('einstellungen-haushalt.png', { fullPage: true });
  });

  test('einstellungen-darstellung', async ({ page }) => {
    await oeffneReiter(page, 'darstellung');
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('einstellungen-darstellung.png');
  });

  test('hilfe', async ({ page }) => {
    await oeffne(page, 'zustand=offen&seite=hilfe');
    await page.locator('[data-hilfe]').waitFor();
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('hilfe.png', { fullPage: true });
  });

  test('einstellungen-dunkel-schmal', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.setViewportSize({ width: 900, height: 900 });
    await oeffneReiter(page, 'berechnung');
    await gruppeAuf(page, 'eingang');
    await zeile(page, 'aufgaben.auszug_fehlt_nach_tagen').click();
    await page.locator('[data-seitenpanel]').waitFor();
    await page.mouse.move(450, 5);
    await expect(page).toHaveScreenshot('einstellungen-dunkel-schmal.png');
  });
});

test('Berechnung: Gruppen, Klartext und „geändert“; Einstellungen anderer Bereiche nur als Sprung', async ({
  page,
}) => {
  await oeffneReiter(page, 'berechnung');
  await expect(page.locator('[data-es-gruppe] > .abschnitt__kopf .abschnitt__titel')).toHaveText([
    'Plan und Vorschau',
    'Monatsabschluss',
    'Verträge und Wächter',
    'Besitz und Energie',
    'Steuern und Betriebe',
    'Eingang und Kontoauszüge',
  ]);
  await expect(zeile(page, 'rechnen.mindestreserve_cent')).toContainText('Mindestreserve');
  await expect(zeile(page, 'rechnen.mindestreserve_cent').locator('.es-zeile__text')).toHaveText('1.000,00 €');
  await expect(zeile(page, 'rechnen.gehaelter_prozent').locator('.es-zeile__text')).toHaveText('90 %');
  // Zugeklappte Gruppen zeigen „geändert“ schon in der Kopfzeile; ihre Zeilen erst nach dem Aufklappen.
  await expect(zeile(page, 'steuermappe.erinnern_ab_monat')).toHaveCount(0);
  await expect(page.locator('[data-es-gruppe="steuern"]')).toContainText('1 von 11 geändert');
  for (const kennung of ['steuern', 'eingang']) await gruppeAuf(page, kennung);
  await expect(zeile(page, 'steuermappe.erinnern_ab_monat')).toContainText('geändert');
  await expect(zeile(page, 'steuermappe.erinnern_ab_monat').locator('.es-zeile__text')).toHaveText('Februar');
  await expect(zeile(page, 'aufgaben.auszug_fehlt_nach_tagen')).toContainText('geändert');
  await expect(zeile(page, 'aufgaben.auszug_fehlt_nach_tagen').locator('.es-zeile__text')).toHaveText('28 Tage');
  await expect(zeile(page, 'rechnen.mindestreserve_cent')).not.toContainText('geändert');
  await expect(page.locator('[data-es-gruppe="steuern"]')).toContainText('1 von 11 geändert');

  // Einstellungen mit eigenem Ort stehen hier nicht, nur der Sprung dorthin.
  await expect(zeile(page, 'ki.modell')).toHaveCount(0);
  await expect(zeile(page, 'paperless.token')).toHaveCount(0);
  await expect(zeile(page, 'kalender.bundesland')).toHaveCount(0);
  await anderswoAuf(page);
  await expect(page.locator('[data-ort]')).toHaveText([
    /^System › Haushalt/,
    /^System › Kategorien und Regeln/,
    /^System › Daten und Sicherung/,
    /^System › KI und Automatik/,
    /^System › Anbindungen › KI/,
    /^System › Anbindungen › Paperless/,
    /^System › Anbindungen › Ordner/,
    /^Besitz › Nebenkosten/,
  ]);
  await page.locator('[data-ort="System › Anbindungen › Paperless"]').click();
  await expect(page.getByRole('heading', { level: 1, name: 'Anbindungen' })).toBeVisible();
  await expect(unterseite(page, 'Anbindungen')).toHaveAttribute('aria-current', 'page');
  // Der Abschnitt Paperless ist offen.
  await expect(page.locator('[data-anbindung="paperless"] > .abschnitt__kopf > .abschnitt__knopf')).toHaveAttribute(
    'aria-expanded',
    'true',
  );
});

test('Sprünge aus „An ihrem eigenen Ort“ landen am richtigen Ort und Abschnitt', async ({ page }) => {
  const ziele: [string, string, string | null][] = [
    ['System › Anbindungen › Ordner', 'Anbindungen', 'ordner'],
    ['System › Anbindungen › KI', 'Anbindungen', 'ki'],
    ['System › KI und Automatik', 'KI und Automatik', null],
    ['System › Haushalt', 'Haushalt', null],
    ['System › Daten und Sicherung', 'Daten und Sicherung', null],
    ['System › Kategorien und Regeln', 'Kategorien und Regeln', null],
    ['Besitz › Nebenkosten', 'Nebenkosten', null],
  ];
  for (const [ort, ueberschrift, abschnitt] of ziele) {
    await oeffneReiter(page, 'berechnung');
    await anderswoAuf(page);
    await page.locator(`[data-ort="${ort}"]`).click();
    await expect(page.getByRole('heading', { level: 1, name: ueberschrift }), ort).toBeVisible();
    if (abschnitt) {
      await expect(
        page.locator(`[data-anbindung="${abschnitt}"] > .abschnitt__kopf > .abschnitt__knopf`),
        ort,
      ).toHaveAttribute('aria-expanded', 'true');
    }
  }
});

test('alte Adressen führen zum neuen Ort', async ({ page }) => {
  const ziele: [string, string, string | null][] = [
    ['ki&reiter=paperless', 'Anbindungen', 'paperless'],
    ['ki&reiter=ordner', 'Anbindungen', 'ordner'],
    // Schritt 6: Der Abschnitt Bank ist ausgebaut – die alte Adresse öffnet die Anbindungen (KI offen).
    ['ki&reiter=bank', 'Anbindungen', 'ki'],
    ['ki&reiter=anbindung-und-kosten', 'Anbindungen', 'ki'],
    ['ki&reiter=automatik-und-datenschutz', 'KI und Automatik', null],
    ['ki&reiter=protokoll', 'KI und Automatik', null],
    ['ki', 'KI und Automatik', null],
    ['einstellungen', 'Konten und Banken', null],
    ['sicherung', 'Daten und Sicherung', null],
  ];
  for (const [adresse, ueberschrift, abschnitt] of ziele) {
    await oeffne(page, `zustand=offen&seite=${adresse}`);
    await expect(page.getByRole('heading', { level: 1, name: ueberschrift }), adresse).toBeVisible();
    await expect(unterseite(page, ueberschrift), adresse).toHaveAttribute('aria-current', 'page');
    if (abschnitt) {
      await expect(
        page.locator(`[data-anbindung="${abschnitt}"] > .abschnitt__kopf > .abschnitt__knopf`),
        adresse,
      ).toHaveAttribute('aria-expanded', 'true');
    }
  }
  // Protokoll: automatische Schritte und Protokoll der Aufträge sind offen.
  await oeffne(page, 'zustand=offen&seite=ki&reiter=protokoll');
  await expect(page.locator('table.ki-protokoll')).toBeVisible();
  await expect(page.locator('[data-ki-schritte] table')).toBeVisible();
  // Darstellung: öffnet den Dialog aus dem Haushaltsmenü.
  await oeffne(page, 'zustand=offen&seite=einstellungen&reiter=darstellung');
  await expect(page.locator('[data-darstellung-dialog]')).toBeVisible();
});

test('Paperless und Ordner sind über die Seitenleiste erreichbar', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=start');
  await page.locator('[data-gruppe="system"]').click();
  await unterseite(page, 'Anbindungen').click();
  await expect(page.getByRole('heading', { level: 1, name: 'Anbindungen' })).toBeVisible();
  for (const abschnitt of ['ki', 'paperless', 'ordner']) {
    await expect(page.locator(`[data-anbindung="${abschnitt}"]`)).toBeVisible();
  }
  await expect(page.locator('[data-anbindung="bank"]')).toHaveCount(0);
});

test('Berechnung: Seitenpanel prüft im Kern, speichert und stellt den Standard wieder her; Liste bleibt sichtbar', async ({
  page,
}) => {
  await oeffneReiter(page, 'berechnung');
  const reserve = zeile(page, 'rechnen.mindestreserve_cent');
  await reserve.click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByRole('heading', { name: 'Mindestreserve' })).toBeVisible();
  await expect(reserve).toHaveAttribute('aria-expanded', 'true');
  await expect(page.locator('[data-es-gruppe="plan"]')).toBeVisible();
  await expect(panel).toContainText('Wird vom freien Betrag immer abgezogen.');
  await expect(panel.locator('[data-standard]')).toHaveText('1.000,00 €');
  const feld = panel.getByLabel('Mindestreserve');
  await expect(feld).toHaveValue('1.000,00');
  await expect(panel.getByText('€', { exact: true })).toBeVisible();
  // Feld getönt (nicht weiß) und genau ein roter Knopf – unten in der Fußleiste.
  expect(await feld.evaluate((e) => getComputedStyle(e).backgroundColor)).not.toBe('rgb(255, 255, 255)');
  await expect(page.locator('.knopf--haupt:visible')).toHaveCount(1);
  await expect(panel.locator('.dialog__fuss .knopf--haupt')).toHaveText('Speichern');
  await expect(panel.locator('.knopf--haupt')).toHaveText('Speichern');
  await expect(panel.getByRole('button', { name: 'Standard wiederherstellen (1.000,00 €)' })).toBeDisabled();

  await feld.fill('zwölf');
  await panel.getByRole('button', { name: 'Speichern' }).click();
  await expect(panel.locator('[data-meldung="fehler"]')).toHaveText(
    'Mindestreserve: „zwölf“ ist kein Betrag. Bitte z. B. 1.000,00 eingeben.',
  );

  await feld.fill('500');
  await feld.press('Enter');
  await expect(panel.locator('[data-meldung="gut"]')).toHaveText('Gespeichert: Mindestreserve – 500,00 €.');
  await expect(reserve.locator('.es-zeile__text')).toHaveText('500,00 €');
  await expect(reserve).toContainText('geändert');
  await expect(panel.locator('[data-jetzt]')).toHaveText('500,00 €');
  await expect(feld).toHaveValue('500,00');

  await panel.getByRole('button', { name: 'Standard wiederherstellen (1.000,00 €)' }).click();
  await expect(panel.locator('[data-meldung="gut"]')).toHaveText('Mindestreserve: wieder der Standard – 1.000,00 €.');
  await expect(reserve.locator('.es-zeile__text')).toHaveText('1.000,00 €');
  await expect(reserve).not.toContainText('geändert');

  // Prozent außerhalb 0–100: Satz aus dem Kern. (Erst den Dialog schließen – er liegt über der Liste.)
  await page.keyboard.press('Escape');
  await expect(reserve).toBeFocused();
  await zeile(page, 'rechnen.gehaelter_prozent').click();
  const prozent = panel.getByLabel('Erwartete Gehälter zählen mit');
  await prozent.fill('120');
  await prozent.press('Enter');
  await expect(panel.locator('[data-meldung="fehler"]')).toHaveText(
    'Erwartete Gehälter zählen mit: Bitte eine ganze Zahl von 0 bis 100 eingeben.',
  );

  // Esc schließt, Fokus zurück auf die Zeile.
  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);
  await expect(zeile(page, 'rechnen.gehaelter_prozent')).toBeFocused();
});

test('Haushalt: Name, Personen (entfernen nur ohne Bezüge), Bundesland als Wahl', async ({ page }) => {
  await oeffneReiter(page, 'haushalt');
  await expect(page.getByLabel('Name des Haushalts')).toHaveValue('Beispielhaushalt');
  await expect(page.locator('[data-person]')).toHaveText([/Tom/, /Lena/]);
  await expect(page.locator('[data-person="2"]')).toContainText('1 Konto · 1 Betrieb');

  // Bundesland: 16 Länder im Klartext.
  const land = page.getByRole('combobox', { name: 'Feiertage für Bankarbeitstage' });
  await expect(land.locator('option')).toHaveCount(16);
  await expect(land.locator('option:checked')).toHaveText('Niedersachsen');
  await land.selectOption({ label: 'Bayern' });
  await expect(page.locator('[data-meldung="gut"]')).toHaveText('Gespeichert: Feiertage für Bankarbeitstage – Bayern.');
  await expect(land.locator('option:checked')).toHaveText('Bayern');

  // Lena hat Bezüge: kein Entfernen, aber der Satz, warum nicht.
  await page.locator('[data-person="2"]').click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.locator('[data-warum-nicht]')).toContainText(
    'Lena lässt sich nicht entfernen, weil noch etwas zugeordnet ist:',
  );
  await expect(panel.getByRole('button', { name: 'Person entfernen' })).toHaveCount(0);

  // Umbenennen.
  await panel.getByLabel('Name').fill('Lena Beispiel');
  await panel.getByRole('button', { name: 'Umbenennen' }).click();
  await expect(panel.locator('[data-meldung="gut"]')).toHaveText('„Lena“ heißt jetzt „Lena Beispiel“.');
  await expect(page.locator('[data-person="2"]')).toContainText('Lena Beispiel');

  // Neue Person, doppelt geht nicht, dann entfernen mit Rückfrage mittig.
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Person hinzufügen' }).click();
  await panel.getByLabel('Name').fill('Tom');
  await panel.getByRole('button', { name: 'Hinzufügen' }).click();
  await expect(panel.locator('[data-meldung="fehler"]')).toHaveText('Eine Person „Tom“ gibt es schon.');
  await panel.getByLabel('Name').fill('Mia');
  await panel.getByRole('button', { name: 'Hinzufügen' }).click();
  await expect(page.getByText('Mia gehört jetzt zum Haushalt.')).toBeVisible();
  const mia = page.locator('[data-person]').filter({ hasText: 'Mia' });
  await expect(mia).toContainText('noch nichts zugeordnet');
  await mia.click();
  await panel.getByRole('button', { name: 'Person entfernen' }).click();
  const frage = page.locator('[data-rueckfrage]');
  await expect(frage).toBeVisible();
  await frage.getByRole('button', { name: 'Entfernen' }).click();
  await expect(page.getByText('Mia wurde entfernt.')).toBeVisible();
  await expect(page.locator('[data-person]')).toHaveCount(2);

  // Name des Haushalts: auch in der Kopfleiste.
  await page.getByLabel('Name des Haushalts').fill('Tom und Lena');
  await page.getByRole('button', { name: 'Namen speichern' }).click();
  await expect(page.getByText('Der Haushalt heißt jetzt „Tom und Lena“.')).toBeVisible();
  await expect(page.locator('.kopfleiste')).toContainText('Tom und Lena');
});

test('Darstellung: gilt sofort, je PC gespeichert, Standard wie Windows', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await oeffneReiter(page, 'darstellung');
  const html = page.locator('html');
  const flaeche = () => page.evaluate(() => getComputedStyle(document.body).backgroundColor);
  const hell = await flaeche();
  await expect(html).not.toHaveAttribute('data-thema');
  await expect(page.getByRole('radio', { name: 'Wie Windows' })).toBeChecked();

  await page.getByRole('radio', { name: 'Dunkel' }).check();
  await expect(html).toHaveAttribute('data-thema', 'dunkel');
  expect(await flaeche()).not.toBe(hell);
  await page.getByRole('radio', { name: 'Groß' }).check();
  await expect(html).toHaveAttribute('data-schrift', 'gross');
  await ohneUeberlauf(page, 'groß');

  // Nach dem Neuladen (gleicher PC) gilt die Wahl weiter – auch vor dem Entsperren.
  await oeffne(page, 'zustand=gesperrt');
  await expect(html).toHaveAttribute('data-thema', 'dunkel');
  await expect(html).toHaveAttribute('data-schrift', 'gross');
  const gespeichert = await page.evaluate(() => window.localStorage.getItem('hhb-darstellung'));
  expect(gespeichert).toBe('{"thema":"dunkel","schrift":"gross"}');

  // Hell erzwingt hell, auch wenn Windows dunkel ist.
  await page.emulateMedia({ colorScheme: 'dark' });
  await oeffneReiter(page, 'darstellung');
  await page.getByRole('radio', { name: 'Hell' }).check();
  expect(await flaeche()).toBe(hell);

  await page.getByRole('button', { name: /Standard wiederherstellen/ }).click();
  await expect(html).not.toHaveAttribute('data-thema');
  await expect(html).not.toHaveAttribute('data-schrift');
  expect(await flaeche()).not.toBe(hell);
});

test('große Schrift und schmales Fenster: kein seitliches Überlaufen', async ({ page }) => {
  await page.addInitScript(() =>
    window.localStorage.setItem('hhb-darstellung', '{"thema":"windows","schrift":"gross"}'),
  );
  await page.setViewportSize({ width: 900, height: 800 });
  for (const reiter of ['haushalt', 'berechnung', 'darstellung']) {
    await oeffneReiter(page, reiter);
    await ohneUeberlauf(page, reiter);
  }
  await oeffneReiter(page, 'berechnung');
  await zeile(page, 'rechnen.mindestreserve_cent').click();
  await ohneUeberlauf(page, 'berechnung mit Panel');
  await page.keyboard.press('Escape');
  for (const breite of [900, 1000, 1440]) {
    await page.setViewportSize({ width: breite, height: 800 });
    for (const seite of ['start', 'konten', 'plan']) {
      await oeffne(page, `zustand=offen&seite=${seite}`);
      await page.locator('.datenstand').waitFor();
      await ohneUeberlauf(page, `${seite} bei ${breite} px`);
      // Die Seitenleiste passt ins Fenster (vh wächst mit zoom und wird zurückgerechnet). Unter 1000 px
      // liegt sie nur auf ☰ über der Seite.
      if (breite >= 1000) {
        const leiste = await page.locator('.leiste').boundingBox();
        expect(leiste?.height ?? 0, `Seitenleiste bei ${breite} px`).toBeLessThanOrEqual(801);
      }
    }
  }
});

test('nur zum Ansehen: Eingaben gesperrt', async ({ page }) => {
  await oeffne(page, 'zustand=offen&nurlesen=1&seite=einstellungen&reiter=berechnung');
  await page.locator('[data-es-weitere="plan"]').getByRole('button', { name: /Weitere Einstellungen/ }).click();
  await zeile(page, 'plan.knapp_unter_cent').click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByLabel('Anschaffung gilt als knapp unter')).toBeDisabled();
  await expect(panel.getByRole('button', { name: 'Speichern' })).toBeDisabled();
  await expect(panel).toContainText('Nur zum Ansehen geöffnet');
});

test('Hilfe: Fragen in Abschnitten, keine Zahlen aus dem Haushalt, Sprünge mit →', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=start');
  await page.getByRole('navigation', { name: 'Bereiche' }).getByRole('button', { name: 'Hilfe', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Hilfe' })).toBeVisible();
  await expect(page.getByText('Dieser Bereich kommt in einem späteren Schritt.')).toHaveCount(0);
  const themen = page.locator('[data-hilfe-thema]');
  await expect(themen).toHaveCount(6);
  await expect(themen.locator('.abschnitt__titel')).toHaveText([
    'Bedienung',
    'Daten und Sicherheit',
    'Schneller ans Ziel',
    'Auswertungen, KI und Vorschläge',
    'Was heißt „vorläufig“?',
    'Tastatur',
  ]);
  // Keine Kennzahlen, keine Beträge.
  await expect(page.locator('[data-kennzahl]')).toHaveCount(0);
  for (const thema of ['daten', 'wege', 'neu', 'vorlaeufig', 'tastatur']) {
    await page.locator(`[data-hilfe-thema="${thema}"] .abschnitt__knopf`).click();
  }
  expect(await page.locator('main').textContent()).not.toMatch(/\d+,\d\d\s*€/);
  await expect(page.locator('[data-hilfe-thema="tastatur"]')).toContainText('„Suchen oder fragen“ öffnen');
  await expect(page.locator('[data-hilfe-thema="tastatur"]')).toContainText('„+ Neu“ öffnen');
  // Schritt 10: die neuen Bedienwege (Befehle, Hineinsehen, Zeitraum, Aktionsmenü, Erklären, Budget, Abgleich).
  const wege = page.locator('[data-hilfe-thema="wege"]');
  for (const frage of [
    'Was kann „Suchen oder fragen“?',
    'Ändert ein Befehl sofort etwas?',
    'Wie komme ich von einer Summe zu den Buchungen dahinter?',
    'Wie lege ich im Diagramm einen Zeitraum fest?',
    'Was steckt hinter „…“ an einer Zeile?',
    'Was macht „Erklären lassen“?',
    'Wie ändere ich ein Budget?',
    'Ich habe keine Kontoauszüge – wie stimmen meine Kontostände trotzdem?',
    'Was ist „Aufgefallen“ auf Start?',
  ]) {
    await expect(wege.getByText(frage, { exact: true })).toBeVisible();
  }
  // die neuen Wege dieser Runde, je mit Sprung-Knopf.
  const neu = page.locator('[data-hilfe-thema="neu"]');
  for (const frage of [
    'Wie sehe ich, wofür das Geld ausgegeben wird?',
    'Kann ich der KI eine Frage zu meinen Finanzen stellen?',
    'Wie passe ich den Start an?',
    'Was sind Rückfragen der KI?',
    'Was ist das Händlerwissen?',
    'Wo trage ich die Kartennummer einer Kreditkarte ein?',
    'Woher kommen die Bankzeichen, und kann ich ein eigenes Bild nehmen?',
    'Kann ich ein KI-Modell auf dem eigenen PC nutzen?',
    'Wie plane ich eine regelmäßige Umbuchung?',
    'Was sind Vertragsvorschläge?',
  ]) {
    await expect(neu.locator('.sy-frage', { hasText: frage }).getByRole('button', { name: /→$/ })).toHaveCount(1);
  }
  // Tastatur: Abschnitt mit Enter zu- und aufklappen.
  const knopf = page.locator('[data-hilfe-thema="tastatur"] .abschnitt__knopf');
  await knopf.focus();
  await page.keyboard.press('Enter');
  await expect(knopf).toHaveAttribute('aria-expanded', 'false');
  await page.keyboard.press('Enter');
  await expect(knopf).toHaveAttribute('aria-expanded', 'true');
  // Sprung „→“ führt zum Ort.
  await page.locator('[data-hilfe-thema="daten"]').getByRole('button', { name: 'Zu Anbindungen →' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Anbindungen' })).toBeVisible();
});
