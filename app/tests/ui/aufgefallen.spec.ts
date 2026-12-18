// Schritt 10 · I: Start-Kachel „Aufgefallen“ – Funde der Analyse im Hintergrund, Rechenweg,
// Ansehen, Später, Nicht interessant (mit Rückgängig), Themen, Fortschritt; dazu der Abschnitt
// „Aufgefallen“ unter System › KI und Automatik und der Prompt im Protokoll.
import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffne } from './hilfen';

const kachel = (page: Page) => page.locator('[data-start-kachel="aufgefallen"]');

async function start(page: Page, angaben = ''): Promise<void> {
  await oeffne(page, `zustand=offen&seite=start${angaben}`);
  await kachel(page).waitFor();
}

/** Szenario mit nachgespielter KI: warten, bis der Lauf fertig ist. */
async function szenarioFertig(page: Page, angaben = ''): Promise<void> {
  await start(page, `&szenario=aufgefallen${angaben}`);
  await expect(kachel(page).locator('[data-aufgefallen-zeile]')).toContainText('Zuletzt analysiert heute');
  await expect(kachel(page)).toHaveAttribute('aria-busy', 'false');
}

test('Beispielhaushalt: ein Fund mit festem Text, Rechenweg hinter der Kennzahl', async ({ page }) => {
  await start(page);
  const k = kachel(page);
  await expect(k.getByRole('heading', { name: 'Aufgefallen' })).toBeVisible();
  await expect(k.locator('[data-fund]')).toHaveCount(1);
  const fund = k.locator('[data-fund]').first();
  await expect(fund).toContainText('Rückgabe möglich bis 08.12.2026: Kopfhörer Funk');
  await expect(fund).toContainText('Noch 8 Tage. Rückgabe (online, 14 Tage).');
  await expect(fund.locator('.pille').first()).toHaveText('Frist');
  await expect(k.locator('[data-aufgefallen-zeile]')).toHaveText('Zuletzt analysiert heute · ohne KI · 1 Fund');
  // Feste Folgefragen als Chips.
  await expect(k.locator('[data-thema]')).toHaveCount(2);

  // Die Kennzahl ist selbst der Knopf zum Rechenweg.
  const wert = fund.getByRole('button', { name: /Zeit bis zur Frist: 8 Tage – Wie gerechnet\?/ });
  await expect(wert.locator('[data-kennzahl]')).toHaveAttribute('data-kennzahl', 'analyse:frist:besitz-widerruf-k4:2026-12-08');
  await wert.click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('Zeit bis zur Frist – wie gerechnet?');
  await expect(dialog).toContainText('08.12.2026');
  await expect(dialog).toContainText('30.11.2026');
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);

  // Gleiche Zahl = gleicher Wert gilt auch mit der Kachel.
  for (const [name, texte] of Object.entries(await kennzahlen(page))) {
    expect(new Set(texte).size, name).toBe(1);
  }
});

test('Szenario: die Analyse läuft im Hintergrund, dann ordnet und formuliert die KI', async ({ page }) => {
  await start(page, '&szenario=aufgefallen');
  const k = kachel(page);
  // Während des Laufs: Fortschritt, die Seite bleibt bedienbar.
  await expect(k.locator('[data-aufgefallen-laeuft]')).toBeVisible();
  await expect(k).toHaveAttribute('aria-busy', 'true');
  await expect(page.getByRole('button', { name: 'Start anpassen …' })).toBeEnabled();
  // Fertig: Reihenfolge und Texte der KI, Zahlen und Rechenwege vom Programm.
  await expect(k.locator('[data-aufgefallen-zeile]')).toContainText('Zuletzt analysiert heute · lokales Modell · 5 Funde');
  await expect(k.locator('[data-aufgefallen-zeile]')).toContainText('Von der KI geordnet und formuliert; jede Zahl gegengeprüft.');
  await expect(k.locator('[data-aufgefallen-laeuft]')).toHaveCount(0);
  const funde = k.locator('[data-fund]');
  await expect(funde).toHaveCount(4);
  await expect(funde.nth(0)).toContainText('Strom: Nachzahlung zeichnet sich ab');
  await expect(funde.nth(0)).toHaveAttribute('data-fund-art', 'prognose.energie');
  await expect(funde.nth(1)).toContainText('Kopfhörer: Rückgabe endet bald');
  await expect(funde.nth(2)).toContainText('Mobilität wird von Monat zu Monat teurer');
  // Zusammengefasst: Der zweite Fund zum Haushalt hängt mit eigener Kennzahl darunter.
  await expect(funde.nth(3)).toContainText('Haushalt: zwei größere Anschaffungen');
  const neben = funde.nth(3).locator('[data-fund-neben]');
  await expect(neben).toHaveCount(1);
  await expect(neben).toContainText('Haushalt: ungewöhnlich große Buchung');
  await expect(neben.locator('[data-kennzahl]')).toHaveText('305,87 €');

  // Die Zahl der Kachel ist die des Rechenwegs: Kosten − Abschläge = Nachzahlung.
  const wert = funde.nth(0).getByRole('button', { name: /Voraussichtliche Nachzahlung: etwa 94 €/ });
  await wert.click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('Voraussichtliche Kosten bis 31.12.2026');
  await expect(dialog).toContainText('Abschläge im Zeitraum');
  await expect(dialog).toContainText('± 10,92 €');
  await expect(dialog.locator('[data-kennzahl^="analyse:prognose.energie"]')).toHaveText('etwa 94 €');
  await page.keyboard.press('Escape');

  for (const [name, texte] of Object.entries(await kennzahlen(page))) {
    expect(new Set(texte).size, name).toBe(1);
  }
});

test('Ansehen springt in die passende Auswertung, Themen öffnen ihre Abfrage', async ({ page }) => {
  await szenarioFertig(page);
  const k = kachel(page);
  // Trend → Überblick › Auswertungen: Mobilität je Monat.
  await k.locator('[data-fund-art="trend"]').getByRole('button', { name: /ansehen/ }).click();
  await expect(page).toHaveURL(/seite=auswertungen/);
  await expect(page.locator('main')).toContainText('Mobilität');
  await expect(page.locator('main')).toContainText('je Monat');
  await expect(page.locator('main')).toContainText('224,96 €');

  // Zurück zum Start: Der Fund ist jetzt „gesehen“ (kein „neu“ mehr), die anderen bleiben neu.
  await page.getByRole('navigation', { name: 'Bereiche' }).getByRole('button', { name: /^Start/ }).click();
  await kachel(page).waitFor();
  const trend = kachel(page).locator('[data-fund-art="trend"]');
  await expect(trend).toBeVisible();
  await expect(trend.locator('.pille--info')).toHaveCount(0);
  await expect(kachel(page).locator('[data-fund-art="frist"] .pille--info')).toHaveText('neu');

  // Thema als Chip → dieselbe Seite mit der Abfrage der Frage.
  await kachel(page).locator('[data-thema]', { hasText: 'Wie haben sich die Tankkosten entwickelt?' }).click();
  await expect(page).toHaveURL(/seite=auswertungen/);
  await expect(page.locator('main')).toContainText('Tanken');
});

test('Ansehen einer ungewöhnlichen Buchung öffnet die Buchung', async ({ page }) => {
  await szenarioFertig(page, '&aufgefallen=ohne');
  const k = kachel(page);
  await expect(k.locator('[data-aufgefallen-zeile]')).toContainText('ohne KI · 5 Funde');
  // Ohne KI: feste Texte, Reihenfolge nach Gewicht, vier sichtbar und einer dahinter.
  await expect(k.locator('[data-fund]')).toHaveCount(4);
  await expect(k.locator('[data-fund]').first()).toHaveAttribute('data-fund-art', 'frist');
  const mehr = k.locator('[data-aufgefallen-mehr]');
  await expect(mehr).toHaveText('1 weiterer Fund');
  await mehr.click();
  await expect(k.locator('[data-fund]')).toHaveCount(5);
  await expect(mehr).toHaveText('Weniger zeigen');
  await k.locator('[data-fund-art="ausreisser.buchung"]').getByRole('button', { name: /ansehen/ }).click();
  await expect(page).toHaveURL(/seite=geld/);
  await expect(page).toHaveURL(/reiter=buchungen/);
});

test('Später und Nicht interessant blenden aus – mit Rückgängig', async ({ page }) => {
  await szenarioFertig(page);
  const k = kachel(page);
  await expect(k.locator('[data-fund]')).toHaveCount(4);

  await k.locator('[data-fund-art="frist"]').getByRole('button', { name: /später/ }).click();
  await expect(k.locator('[data-fund-art="frist"]')).toHaveCount(0);
  await expect(k.locator('[data-fund]')).toHaveCount(3);
  const meldung = page.locator('.meldung', { hasText: 'Ausgeblendet bis 07.12.2026.' });
  await expect(meldung).toBeVisible();
  await meldung.getByRole('button', { name: 'Rückgängig' }).click();
  await expect(k.locator('[data-fund-art="frist"]')).toHaveCount(1);
  await expect(page.locator('.meldung', { hasText: 'Der Fund steht wieder da.' })).toBeVisible();

  await k.locator('[data-fund-art="trend"]').getByRole('button', { name: /nicht interessant/ }).click();
  await expect(k.locator('[data-fund-art="trend"]')).toHaveCount(0);
  await expect(page.locator('.meldung', { hasText: 'Funde der Art „Trend“ stehen künftig weiter unten.' })).toBeVisible();
  await expect(k.locator('[data-aufgefallen-zeile]')).toContainText('4 Funde');
});

test('Tastatur: Kennzahl, Ansehen, Später und Themen sind erreichbar', async ({ page }) => {
  await szenarioFertig(page);
  const k = kachel(page);
  const erster = k.locator('[data-fund]').first();
  await erster.locator('.af__wert').focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('dialog')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  // Der Reihe nach: Kennzahl → Ansehen → Später → Nicht interessant.
  await erster.locator('.af__wert').focus();
  await page.keyboard.press('Tab');
  await expect(erster.locator('[data-fund-ansehen]')).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(erster.locator('[data-fund-spaeter]')).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(erster.locator('[data-fund-nicht]')).toBeFocused();
  await k.locator('[data-thema]').first().focus();
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/seite=auswertungen/);
});

test('Start anpassen: „Aufgefallen“ lässt sich ausblenden', async ({ page }) => {
  await start(page);
  await page.getByRole('button', { name: 'Start anpassen …' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('Aufgefallen');
  await page.keyboard.press('Escape');
});

test.describe('Bilder', () => {
  test('Kachel mit KI-Text (hell)', async ({ page }) => {
    await szenarioFertig(page);
    await expect(kachel(page)).toHaveScreenshot('aufgefallen-ki.png');
  });

  test('Kachel mit KI-Text (dunkel)', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await szenarioFertig(page);
    await expect(kachel(page)).toHaveScreenshot('aufgefallen-ki-dunkel.png');
  });

  test('Kachel ohne KI, alle Funde (hell)', async ({ page }) => {
    await szenarioFertig(page, '&aufgefallen=ohne');
    await kachel(page).locator('[data-aufgefallen-mehr]').click();
    await expect(kachel(page)).toHaveScreenshot('aufgefallen-ohne-ki.png', { maxDiffPixelRatio: 0.02 });
  });

  test('Kachel während des Laufs', async ({ page }) => {
    await start(page, '&szenario=aufgefallen&aufgefallen=laeuft');
    await expect(kachel(page).locator('[data-aufgefallen-laeuft]')).toBeVisible();
    await expect(kachel(page)).toHaveScreenshot('aufgefallen-laeuft.png');
  });

  test('Start im Szenario bei 900 px ohne seitliches Überlaufen', async ({ page }) => {
    await page.setViewportSize({ width: 900, height: 1000 });
    await szenarioFertig(page);
    const breite = await page.evaluate(() => [document.documentElement.scrollWidth, window.innerWidth]);
    expect(breite[0] ?? 0).toBeLessThanOrEqual(breite[1] ?? 0);
    await expect(kachel(page)).toHaveScreenshot('aufgefallen-ki-900.png');
  });

  test('Rechenweg eines Fundes', async ({ page }) => {
    await szenarioFertig(page);
    await kachel(page).locator('[data-fund-art="trend"] .af__wert').click();
    await expect(page.getByRole('dialog')).toHaveScreenshot('aufgefallen-rechenweg.png');
  });
});

test('System › KI und Automatik: Abschnitt „Aufgefallen“ und Prompt im Protokoll', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=ki');
  const abschnitt = page.locator('[data-ki-analyse]');
  await abschnitt.waitFor();
  await expect(abschnitt).toContainText('Aufgefallen');
  // Zugeklappt mit Kurzzeile; aufklappen.
  await abschnitt.getByRole('button', { name: /Aufgefallen/ }).first().click();
  const aktiv = abschnitt.locator('[data-ki-analyse-aktiv]');
  const kosten = abschnitt.locator('[data-ki-analyse-kosten]');
  await expect(aktiv).toBeChecked();
  await expect(kosten).not.toBeChecked();
  await expect(abschnitt.locator('[data-ki-analyse-schwellen]')).toContainText('Trend ab');
  await expect(abschnitt.locator('[data-ki-analyse-schwellen]')).toContainText('3 Monaten in Folge');
  await aktiv.click();
  await expect(aktiv).not.toBeChecked();
  await expect(kosten).toBeDisabled();
});
