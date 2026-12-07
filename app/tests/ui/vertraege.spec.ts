import { expect, test, type Locator, type Page } from '@playwright/test';
import { kennzahlen, oeffneSeite, unterseite } from './hilfen';

// P3 · Verträge und Wächter. Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json).

async function oeffneVertraege(page: Page) {
  await oeffneSeite(page, 'vertraege');
  await page.locator('[data-vertragsliste]').waitFor();
  await page.locator('[data-vertrag-kopf]').waitFor();
}

/** Klappt einen Abschnitt auf, falls er zu ist. */
async function aufklappen(abschnitt: Locator) {
  const knopf = abschnitt.locator('.abschnitt__knopf').first();
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
}

/** Wechselt die Unterseite über die Seitenleiste; im schmalen Fenster vorher über ☰ öffnen. */
async function zuUnterseite(page: Page, name: string) {
  if (!(await page.getByRole('navigation', { name: 'Bereiche' }).isVisible())) {
    await page.getByRole('button', { name: 'Menü ausklappen' }).click();
  }
  await unterseite(page, name).click();
}

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

test.describe('Bildvergleich Verträge', () => {
  test('vertraege', async ({ page }) => {
    await oeffneVertraege(page);
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('vertraege.png', { fullPage: true });
  });

  test('vertrag-panel', async ({ page }) => {
    await oeffneVertraege(page);
    await page.getByRole('button', { name: /^Mobilfunk/ }).click();
    await expect(page.locator('[data-vertrag-kopf]')).toContainText('Mobilfunk · Mobilfunk Anbieter');
    const zahlungen = page.locator('[data-zahlungen]');
    await aufklappen(zahlungen);
    await zahlungen.getByRole('button', { name: /wie gerechnet/ }).click();
    await page.locator('[data-seitenpanel]').waitFor();
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('vertrag-panel.png');
  });

  test('waechter-schreiben', async ({ page }) => {
    await oeffneVertraege(page);
    await unterseite(page, 'Wächter').click();
    const preis = page.locator('[data-hinweis="preis"]');
    await expect(preis).toContainText('+5,00 € je Monat, +60,00 € im Jahr');
    await preis.getByRole('button', { name: 'Schreiben entwerfen' }).click();
    await page.locator('[data-schreiben]').waitFor();
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('waechter-schreiben.png');
  });
});

// ── Schritt 4 · T2: Vergleichen und Maßnahmen ──

async function oeffneReiter(page: Page, reiter: string, warten: string) {
  await oeffneVertraege(page);
  await zuUnterseite(page, reiter);
  await page.locator(warten).first().waitFor();
}

/** Wählt die vorbereitete Auswahl (Sondertilgung + Jahreszahlung Hausrat) und rechnet gemeinsam. */
async function gemeinsamRechnen(page: Page) {
  const karte = page.locator('[data-massnahmen]');
  await karte.getByRole('checkbox', { name: /^Sondertilgung Autokredit/ }).check();
  await karte.getByRole('checkbox', { name: /^Jahreszahlung Hausrat und Haftpflicht/ }).check();
  await karte.getByRole('button', { name: 'Gemeinsam rechnen', exact: true }).click();
  await page.locator('[data-massnahmen-ergebnis]').waitFor();
}

test.describe('Bildvergleich Vergleichen und Maßnahmen', () => {
  test('vertraege-vergleichen', async ({ page }) => {
    await oeffneReiter(page, 'Vergleichen', '[data-vergleich]');
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('vertraege-vergleichen.png', { fullPage: true });
  });

  test('vertraege-massnahmen', async ({ page }) => {
    await oeffneReiter(page, 'Maßnahmen', '[data-massnahmen]');
    await gemeinsamRechnen(page);
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('vertraege-massnahmen.png', { fullPage: true });
  });

  test('vertraege-angebot-panel', async ({ page }) => {
    await oeffneReiter(page, 'Vergleichen', '[data-vergleich]');
    await page.getByRole('button', { name: 'Bearbeiten Versicherung Nordlicht · Kombi Plus' }).click();
    await page.locator('[data-seitenpanel]').waitFor();
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('vertraege-angebot-panel.png');
  });

  test('vertraege-vergleichen-dunkel-schmal', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.setViewportSize({ width: 900, height: 1000 });
    await oeffneReiter(page, 'Vergleichen', '[data-vergleich]');
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('vertraege-vergleichen-dunkel-schmal.png', { fullPage: true });
  });
});

test('Vergleichen: Beitrag im Jahr, Angebot erforderlich, veraltet zählt nicht', async ({ page }) => {
  await oeffneReiter(page, 'Vergleichen', '[data-vergleich]');
  const hausrat = page.getByRole('region', { name: 'Vergleich Hausrat und Haftpflicht' });
  // Eigener Vertrag: 186,40 € × 12; Angebot jährlich; beides auf ein Jahr gebracht.
  await expect(hausrat).toContainText('2.236,80 €');
  await expect(hausrat).toContainText('2.064,00 €');
  await expect(hausrat).toContainText('Quelle: Angebot per E-Mail · abgerufen 18.11.2026 · gültig bis 18.12.2026');
  await expect(hausrat.locator('[data-vergleich-satz]')).toContainText(
    'Bei vergleichbarer Leistung spart Versicherung Nordlicht · Kombi Plus im ersten Jahr 172,80 €.',
  );
  // Das abgelaufene Angebot ist sichtbar, aber ohne Ersparnis.
  await expect(hausrat).toContainText('veraltet');
  await expect(hausrat).toContainText('Veraltet seit 31.10.2026 – nicht mehr im Vergleich');
  await expect(hausrat.locator('[data-vergleich-satz]')).toContainText('1 veraltetes Angebot wird nicht mehr mitgerechnet');
  // Ohne Angebot: kein geschätzter Beitrag.
  const kfz = page.getByRole('region', { name: 'Vergleich Kfz-Versicherung' });
  await expect(kfz.locator('[data-vergleich-satz]')).toContainText('Angebot erforderlich');
  // Kredit gegen den Markt: Grenze der Wechselkosten.
  const kredit = page.getByRole('region', { name: 'Autokredit gegen den Markt' });
  await expect(kredit).toContainText('Umschulden lohnt sich, solange die Wechselkosten unter 69,55 € bleiben.');
  await expect(kredit).toContainText('kein Vorteil');
  await aufklappen(page.locator('[data-markt]'));
  // Zwei von Hand eingetragene Konditionen und neun Durchschnitte der Bundesbank (Schritt 9 · K).
  await expect(page.locator('[data-markt] tbody tr')).toHaveCount(11);
  await expect(page.locator('[data-markt]')).toContainText('Zinsstatistik der Bundesbank (Beispielwert)');

  // Rechenweg der Ersparnis: gleiche Zahl = gleicher Wert.
  await hausrat.getByRole('button', { name: /172,80 €/ }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('Einmalige Kosten des Wechsels');
  const alle = await kennzahlen(page);
  for (const [name, texte] of Object.entries(alle)) {
    expect([...new Set(texte)], `Kennzahl ${name}`).toHaveLength(1);
  }
  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);
});

test('Angebot und Marktkondition im Seitenpanel; ohne Quelle wird nichts gespeichert', async ({ page }) => {
  await oeffneReiter(page, 'Vergleichen', '[data-vergleich]');
  const hausrat = page.getByRole('region', { name: 'Vergleich Hausrat und Haftpflicht' });
  await hausrat.getByRole('button', { name: 'Angebot eintragen' }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('Neues Angebot');
  // Die Liste bleibt sichtbar; die KI ist im Beispiel aus → kein „Aus Text lesen“.
  await expect(hausrat).toBeVisible();
  await expect(panel.locator('[data-aus-text]')).toHaveCount(0);
  await expect(panel.getByLabel('Beitrag je Zahlung in €')).toHaveAttribute('placeholder', 'leer = Angebot erforderlich');
  await panel.getByLabel('Anbieter').fill('Versicherung Beispiel');
  await panel.getByLabel('Quelle', { exact: true }).fill('Angebot per Brief');
  await panel.getByLabel('Gültig bis').fill('31.01.2027');
  await panel.getByRole('button', { name: 'Speichern' }).click();
  await expect(panel.locator('[data-meldung="gut"]')).toContainText('Vorschau');
  await page.keyboard.press('Escape');

  await page.getByRole('button', { name: 'Marktkondition eintragen' }).click();
  await expect(panel).toContainText('Neue Marktkondition');
  await expect(panel.getByLabel('Effektiver Jahreszins in %')).toBeVisible();
  await expect(panel.getByLabel('Quelle', { exact: true })).toHaveAttribute('required', '');
  await ohneUeberlauf(page, 'Marktkondition');
});

test('Maßnahmen: gemeinsam rechnen, Ausschluss, Wirkung messen', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 1000 });
  await oeffneReiter(page, 'Maßnahmen', '[data-massnahmen]');
  const karte = page.locator('[data-massnahmen]');
  await expect(karte).toContainText('Kfz-Versicherung: 412,80 € am 15.12.2026 von Gemeinschaftskonto – steht schon im Plan');
  // Sich ausschließende Varianten: Mit der Sondertilgung sind Ablösen und Umschulden gesperrt.
  await karte.getByRole('checkbox', { name: /^Sondertilgung Autokredit/ }).check();
  await expect(karte.getByRole('checkbox', { name: /^Ablösen Autokredit/ })).toBeDisabled();
  await expect(karte.getByRole('checkbox', { name: /^Umschulden Autokredit/ })).toBeDisabled();
  await expect(karte.locator('[data-massnahme^="abloesen"]')).toContainText('Gesperrt: Nicht zusammen mit');
  await expect(karte.getByRole('checkbox', { name: /^Jahreszahlung Mobilfunk/ })).toBeEnabled();
  await karte.getByRole('checkbox', { name: /^Sondertilgung Autokredit/ }).uncheck();
  await expect(karte.getByRole('checkbox', { name: /^Ablösen Autokredit/ })).toBeEnabled();

  await gemeinsamRechnen(page);
  const ergebnis = page.locator('[data-massnahmen-ergebnis]');
  await expect(ergebnis.locator('[data-tiefster-satz]')).toContainText(
    'Niedrigster Stand mit allen 2 Maßnahmen: −1.924,04 € am 21.12.2026 auf Gemeinschaftskonto.',
  );
  await expect(ergebnis.locator('[data-wirkung-konten] tbody tr')).toHaveCount(3);
  await expect(ergebnis).toContainText('Engpass entsteht');
  await ohneUeberlauf(page, 'Maßnahmen');
  const alle = await kennzahlen(page);
  expect(Object.keys(alle)).toContain('massnahmen_ersparnis');
  for (const [name, texte] of Object.entries(alle)) {
    expect([...new Set(texte)], `Kennzahl ${name}`).toHaveLength(1);
  }
  // Andere Angaben rechnet nur das Programm – das sagt die Vorschau ehrlich.
  await karte.getByLabel('Betrag in €').first().fill('2.000,00');
  await karte.getByRole('button', { name: 'Gemeinsam rechnen', exact: true }).click();
  await expect(karte.getByRole('alert')).toContainText('Gerechnet wird nur im Programm');

  // Wirkung: geplant, realisiert und Prognosefehler getrennt, jede Zahl mit Rechenweg.
  const wirkung = page.locator('[data-wirkung]');
  await expect(wirkung).toContainText('Hausrat: Selbstbehalt auf 150 € erhöht');
  await expect(wirkung).toContainText('Bis heute 24,00 € gespart, geplant waren 28,00 €. Prognosefehler: −4,00 €.');
  await wirkung.getByRole('button', { name: /−4,00 €/ }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('Aus den Zahlungen: realisiert − geplant');
  await expect(panel).toContainText('Aus den Wechselkosten: geplant − tatsächlich');
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Umgesetzte Maßnahme festhalten' }).click();
  await expect(panel).toContainText('Umgesetzte Maßnahme');
  await expect(wirkung).toBeVisible();
  await ohneUeberlauf(page, 'Umgesetzte Maßnahme');
});

test('Liste nach Art mit Belastung; gleiche Zahl = gleicher Wert', async ({ page }) => {
  await oeffneVertraege(page);
  const liste = page.locator('[data-vertragsliste]');
  // dieselben Gruppen wie die Vertragsvorschläge.
  await expect(liste.locator('.vt-gruppe > span:first-child')).toHaveText([
    'Versicherungen',
    'Kredite und Finanzierungen',
    'Abos, Telefon und Mitgliedschaften',
    'Beendet',
  ]);
  await expect(liste.getByRole('button', { name: /^Mobilfunk/ })).toContainText('+60,00 € im Jahr');

  // Jede Kennzahl hat überall denselben Text – auch im Rechenweg.
  const alle: Record<string, Set<string>> = {};
  const merken = (gefunden: Record<string, string[]>) => {
    for (const [name, texte] of Object.entries(gefunden)) {
      const menge = (alle[name] ??= new Set());
      texte.forEach((text) => menge.add(text));
    }
  };
  merken(await kennzahlen(page));
  await page.getByRole('button', { name: 'Wie gerechnet?' }).nth(1).click();
  await page.locator('[data-seitenpanel]').waitFor();
  merken(await kennzahlen(page));
  expect(Object.keys(alle)).toContain('vertraege_jahresbelastung');
  for (const [name, texte] of Object.entries(alle)) {
    expect([...texte], `Kennzahl ${name}`).toHaveLength(1);
  }
  // Esc schließt das Panel.
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-seitenpanel]')).toHaveCount(0);
});

test('Autokredit: Tilgungsplan, Varianten und Fristen', async ({ page }) => {
  await oeffneVertraege(page);
  // Versicherungen stehen jetzt vor den Krediten (Reihenfolge wie bei den Vorschlägen).
  await page.locator('[data-vertragsliste]').getByRole('button', { name: /^Autokredit/ }).click();
  const kopf = page.locator('[data-vertrag-kopf]');
  await expect(kopf).toContainText('Autokredit · Autobank Muster');
  await expect(kopf).toContainText('Restschuld');
  await expect(kopf).toContainText('Geprüft gegen den Vertrag');
  // Zugeklappt zeigt der Tilgungsplan die nächste Rate in der Kopfzeile.
  const plan = page.locator('[data-tilgungsplan]');
  await expect(plan.locator('.abschnitt__knopf')).toContainText('nächste Rate 01.12.2026');
  await aufklappen(plan);
  await expect(plan.locator('tbody tr')).toHaveCount(6);
  // Der ganze Plan öffnet als Dialog.
  await plan.getByRole('button', { name: 'Alle 59 Raten zeigen' }).click();
  const allePlan = page.locator('[data-tilgungsplan-dialog]');
  await expect(allePlan.locator('tbody tr')).toHaveCount(59);
  await page.keyboard.press('Escape');
  await expect(allePlan).toHaveCount(0);

  const varianten = page.locator('[data-varianten]');
  await expect(varianten.locator('.abschnitt__knopf')).toContainText('Restschuld dann 6.526,72 €');
  await aufklappen(varianten);
  await expect(varianten.locator('[data-variante="sondertilgen"]')).toContainText('lohnt sich');
  await expect(varianten).toContainText('solange die Wechselkosten unter');
  // Varianten rechnen im Dialog. In der Vorschau wird nicht neu gerechnet – das sagt sie ehrlich.
  await varianten.getByRole('button', { name: 'Varianten rechnen' }).click();
  const rechnen = page.locator('[data-varianten-dialog]');
  await rechnen.getByLabel('Sondertilgung in €').fill('2.000,00');
  await rechnen.getByRole('button', { name: 'Neu rechnen' }).click();
  await expect(rechnen.getByRole('alert')).toContainText('Neu gerechnet wird nur im Programm');
  await expect(rechnen.locator('[data-variante="sondertilgen"]')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(rechnen).toHaveCount(0);

  // Status ändern im Dialog
  await page.getByRole('button', { name: 'Status ändern' }).click();
  const statusDialog = page.locator('[data-status-dialog]');
  await expect(statusDialog.getByLabel('Neuer Status')).toHaveValue('gekuendigt');
  await statusDialog.getByLabel('Datum').fill('31.12.2026');
  await statusDialog.getByRole('button', { name: 'Übernehmen' }).click();
  await expect(statusDialog).toHaveCount(0);
  await expect(page.locator('[data-meldung="gut"]')).toContainText('Vorschau');

  // Buchung von Hand zuordnen im Dialog
  await page.getByRole('button', { name: 'Buchung von Hand zuordnen' }).click();
  await expect(page.locator('[data-zuordnen-dialog]').getByRole('list', { name: 'Mögliche Buchungen' })).toBeVisible();
  await page.keyboard.press('Escape');

  // Eine dringende Frist steht offen da und in der Kopfzeile des Abschnitts.
  await page.getByRole('button', { name: /^Kfz-Versicherung/ }).click();
  const fristen = page.locator('[data-fristen]');
  await expect(fristen.locator('.abschnitt__knopf')).toContainText('30.11.2026');
  await aufklappen(fristen);
  await expect(fristen).toContainText('Kündigung zum 31.12.2026 bis 30.11.2026 möglich');
  // Frist eintragen im Dialog
  await fristen.getByRole('button', { name: 'Frist eintragen' }).click();
  const fristDialog = page.locator('[data-frist-dialog]');
  await fristDialog.getByLabel('Datum').fill('15.01.2027');
  await fristDialog.getByLabel('Worum es geht').fill('Beitragsanpassung prüfen');
  await fristDialog.getByRole('button', { name: 'Frist speichern' }).click();
  await expect(fristDialog).toHaveCount(0);
  await expect(page.locator('[data-meldung="gut"]')).toContainText('Vorschau');
});

test('Vertrag anlegen: Formular im Dialog, Liste bleibt sichtbar, danach Meldung', async ({ page }) => {
  await oeffneVertraege(page);
  await page.getByRole('button', { name: 'Vertrag anlegen' }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('Neuer Vertrag');
  await expect(page.locator('[data-vertragsliste]')).toBeVisible();
  await panel.getByLabel('Name').fill('Streaming');
  await panel.getByLabel('Betrag je Zahlung in €').fill('17,99');
  // Mit Kalender am Datumsfeld.
  await expect(panel.getByRole('button', { name: 'Kalender öffnen' }).first()).toBeVisible();
  await panel.getByRole('button', { name: 'Speichern' }).click();
  // Nach dem Speichern schließt der Dialog; die Meldung sagt ehrlich, dass die Vorschau nichts speichert.
  await expect(panel).toHaveCount(0);
  await expect(page.locator('.meldung')).toContainText('Vorschau');
});

test('Wächter und Erstattungen; schmales Fenster ohne Überlauf', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 900 });
  await oeffneVertraege(page);
  await ohneUeberlauf(page, 'Verträge');
  await zuUnterseite(page, 'Wächter');
  const waechter = page.locator('[data-waechter]');
  await expect(waechter.locator('[data-hinweis]')).toHaveCount(2);
  await expect(waechter.locator('[data-hinweis="neue_lastschrift"]')).toContainText('Fitnessstudio Hafenkante');
  await expect(waechter.locator('[data-hinweis="neue_lastschrift"]')).toContainText('bis 21.01.2027');
  await ohneUeberlauf(page, 'Wächter');
  await zuUnterseite(page, 'Erstattungen');
  await expect(page.locator('[data-erstattungen]')).toContainText('Rücksendung Wasserkocher');
  await expect(page.locator('[data-erstattungen]')).toContainText('39,95 €');
  await ohneUeberlauf(page, 'Erstattungen');
  // Zeile anklicken öffnet die Einzelheiten im Dialog; Speichern steht in der Fußleiste.
  await page.locator('[data-erstattungen] tbody tr').filter({ hasText: 'Rücksendung Wasserkocher' }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('Noch offen');
  await expect(panel.getByRole('button', { name: 'Kommt nicht mehr' })).toBeVisible();
  await expect(panel.getByRole('button', { name: 'Speichern' })).toBeVisible();
  await ohneUeberlauf(page, 'Erstattung im Dialog');
});
