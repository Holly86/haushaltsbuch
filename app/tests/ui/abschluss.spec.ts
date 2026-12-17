import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffne, oeffneSeite, unterseite } from './hilfen';

// P2 · Geld › Monatsabschluss mit dem Beispielhaushalt: Oktober abgeschlossen, November läuft noch
// (Bargeld gezählt 2,50 € weniger als gebucht). Schritt 10 · B2b: Lenas Abgleich mit der Banking-App
// vom 28.11. nennt 12,00 € weniger als gerechnet – ein Nachweis „laut Banking-App“ mit Differenz.

/** Die Karte „Differenz“ eines Kontos (jede hat ihren eigenen Knopf „Kontrollbuchung anlegen“). */
const differenz = (page: Page, konto: string) => page.locator('.abschluss-differenz').filter({ hasText: konto });

const monatImKopf = (page: Page) => page.locator('#kopf-kontext [data-monat-titel]');

async function oeffneAbschluss(page: Page, zusatz = ''): Promise<void> {
  await oeffne(page, `zustand=offen&seite=geld&reiter=monatsabschluss${zusatz}`);
  await page.locator('[data-abschluss-zeile]').first().waitFor();
}

test.describe('Bildvergleich Monatsabschluss', () => {
  test('monatsabschluss', async ({ page }) => {
    await oeffneAbschluss(page);
    await expect(monatImKopf(page)).toHaveText('November 2026');
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('monatsabschluss.png');
  });

  test('monatsabschluss-ablauf', async ({ page }) => {
    await oeffneAbschluss(page);
    await differenz(page, 'Bargeld').getByRole('button', { name: 'Kontrollbuchung anlegen' }).click();
    const frage = page.locator('[data-abschluss-frage]');
    await expect(frage).toBeVisible();
    await expect(frage).toContainText('Kontrollbuchung über −2,50 € auf Bargeld am 30.11.2026');
    await expect(page).toHaveScreenshot('monatsabschluss-ablauf.png');
  });
});

test('November: Schritte, Differenz und offene Punkte getrennt', async ({ page }) => {
  await oeffneAbschluss(page);
  await expect(page.getByText('läuft noch', { exact: true })).toBeVisible();
  // Hauptknopf gesperrt, mit Grund
  await expect(page.getByRole('button', { name: 'November abschließen' })).toBeDisabled();
  await expect(page.locator('#abschluss-grund')).toContainText('Abschließen geht ab 01.12.2026');
  // Bargeld mit Differenz
  const bargeld = page.locator('[data-abschluss-zeile]').filter({ hasText: 'Bargeld' });
  await expect(bargeld).toContainText('Differenz −2,50 €');
  // Gruppen mit Sprung
  for (const kennung of ['zeitraeume', 'ohne_kategorie', 'vorschlaege', 'belege', 'vormerkungen']) {
    await expect(page.locator(`[data-abschluss-gruppe="${kennung}"]`)).toBeVisible();
  }
  // Gruppen sind zu und zeigen ihre Erklärung als Kurzzeile; „vorläufig“ bleibt sichtbar.
  const zeitraeume = page.locator('[data-abschluss-gruppe="zeitraeume"]');
  await expect(zeitraeume).toContainText('Der Stand dort ist vorläufig.');
  await zeitraeume.locator('.abschnitt__knopf').click();
  // Lenas Girokonto ist bis zum Abgleich mit der Banking-App (28.11.) verglichen; offen sind die Tage danach.
  await expect(zeitraeume).toContainText('Girokonto Lena · 29.11.–30.11.');
  // Die Saldenprobe nennt die Differenzen schon in der Kopfzeile.
  const kopf = page.getByRole('region', { name: 'Saldenprobe je Konto' }).locator('.abschnitt__kopf');
  await expect(kopf).toContainText('Bargeld: Differenz −2,50 €');
  await expect(kopf).toContainText('Girokonto Lena: Differenz −12,00 €');
  // Rückfrage abbrechen ändert nichts
  await differenz(page, 'Bargeld').getByRole('button', { name: 'Kontrollbuchung anlegen' }).click();
  await page.getByRole('button', { name: 'Abbrechen' }).click();
  await expect(page.locator('[data-abschluss-frage]')).toHaveCount(0);
  // Sprung „→“ aus einer Gruppe führt zu den Buchungen
  await page
    .locator('[data-abschluss-gruppe="ohne_kategorie"]')
    .getByRole('button', { name: 'Buchungen zuordnen →' })
    .click();
  await expect(unterseite(page, 'Buchungen')).toHaveAttribute('aria-current', 'page');
});

test('Abgleich mit der Banking-App zählt als Nachweis: gekennzeichnet, mit Rangfolge im Rechenweg', async ({ page }) => {
  await oeffneAbschluss(page);
  // Der Kopf der Saldenprobe ist ein Etikett-Kopf wie bei allen Tabellen (kräftige Linie).
  const kopf = page.locator('.abschluss-tabelle__kopf');
  await expect(kopf).toContainText('Nachweis sagt');
  expect(await kopf.evaluate((e) => getComputedStyle(e).textTransform)).toBe('uppercase');
  expect(await kopf.evaluate((e) => getComputedStyle(e).borderBottomWidth)).toBe('2px');

  const lena = page.locator('[data-abschluss-zeile]').filter({ hasText: 'Girokonto Lena' });
  // In der Spalte „Nachweis sagt“: der Stand laut Banking-App mit Kennzeichnung und Tag.
  await expect(lena).toContainText('laut Banking-App am 28.11.');
  await expect(lena).toContainText('Differenz −12,00 €');
  // Die Karte zur Differenz nennt die Quelle.
  const karte = differenz(page, 'Girokonto Lena');
  await expect(karte).toContainText('Banking-App zeigt 12,00 € weniger als die Buchungen');
  await expect(karte).toContainText('Stand laut Banking-App am 28.11.2026');

  // Im Dialog des Kontos: Vergleich mit dem Nachweis und der Satz zur Rangfolge.
  await lena.click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('Vergleich mit dem Nachweis');
  await expect(panel).toContainText('Stand laut Banking-App am 28.11.2026');
  await expect(panel.locator('[data-abschluss-rangfolge]')).toContainText('Rangfolge: Kontoauszug vor Banking-App.');
  await expect(panel.locator('[data-abschluss-rangfolge]')).toContainText('widerspricht der Kontoauszug, gilt er');
  await expect(page).toHaveScreenshot('monatsabschluss-banking-app.png');
  await page.keyboard.press('Escape');

  // Ein Konto mit Kontoauszug zeigt den Satz nicht.
  await page.locator('[data-abschluss-zeile]').filter({ hasText: 'Gemeinschaftskonto' }).click();
  await expect(page.locator('[data-seitenpanel]')).toContainText('Vergleich mit dem Nachweis');
  await expect(page.locator('[data-abschluss-rangfolge]')).toHaveCount(0);
});

test('Oktober ist abgeschlossen und stimmt; Konto zeigt den Rechenweg', async ({ page }) => {
  await oeffneAbschluss(page);
  await page.getByRole('button', { name: 'Monat zurück' }).click();
  await expect(monatImKopf(page)).toHaveText('Oktober 2026');
  await expect(page.getByText('abgeschlossen', { exact: true })).toBeVisible();
  await expect(page.getByText('abgeschlossen am 03.11.2026')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Oktober wieder öffnen' })).toBeVisible();
  const zeilen = page.locator('[data-abschluss-zeile]');
  await expect(zeilen).toHaveCount(6);
  await expect(zeilen.filter({ hasText: 'stimmt' })).toHaveCount(6);
  await zeilen.filter({ hasText: 'Gemeinschaftskonto' }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('Wie gerechnet?');
  await expect(panel.locator('.rechenweg__ergebnis')).toContainText('1.902,11 €');
  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);
  // Wieder öffnen nur mit Grund
  await page.getByRole('button', { name: 'Oktober wieder öffnen' }).click();
  const frage = page.locator('[data-abschluss-frage]');
  await expect(frage.getByRole('button', { name: 'Oktober wieder öffnen' })).toBeDisabled();
  await frage.getByLabel('Grund').fill('Kategorie korrigieren');
  await expect(frage.getByRole('button', { name: 'Oktober wieder öffnen' })).toBeEnabled();
  await page.keyboard.press('Escape');
});

test('gleiche Zahl = gleicher Wert: Ende im laufenden Monat = Kontostand in Konten', async ({ page }) => {
  await oeffneSeite(page, 'konten');
  const konten = await kennzahlen(page);
  await oeffneAbschluss(page);
  const november = await kennzahlen(page);
  const staende = Object.keys(konten).filter((name) => /^kontostand:\d+$/.test(name));
  expect(staende.length).toBe(6);
  for (const name of staende) {
    expect(november[name]?.[0], `${name} im Monatsabschluss`).toBe(konten[name]?.[0]);
  }
  // Ende Oktober = Anfang November (gleiche Kennzahl, gleicher Wert)
  await page.getByRole('button', { name: 'Monat zurück' }).click();
  await expect(monatImKopf(page)).toHaveText('Oktober 2026');
  const oktober = await kennzahlen(page);
  const gemeinsam = Object.keys(oktober).filter((name) => name in november);
  expect(gemeinsam.length).toBeGreaterThanOrEqual(6);
  for (const name of gemeinsam) {
    expect(oktober[name]?.[0], name).toBe(november[name]?.[0]);
  }
  // Auf einer Seite hat jede Kennzahl genau einen Wert.
  for (const seite of [november, oktober]) {
    for (const [name, texte] of Object.entries(seite)) {
      expect(new Set(texte).size, name).toBe(1);
    }
  }
});

test('schmales Fenster: kein seitliches Überlaufen der Seite', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 900 });
  await oeffneAbschluss(page);
  const breiter = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  expect(breiter).toBe(false);
});

test('Der Monat in Zahlen: Klick auf den Wert zeigt den Rechenweg im Dialog', async ({ page }) => {
  await oeffneAbschluss(page);
  const knopf = page.getByRole('button', { name: /^Einnahmen: .* – Wie gerechnet\?$/ });
  const text = (await knopf.textContent()) ?? '';
  await knopf.click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.locator('.rechenweg li')).not.toHaveCount(0);
  await expect(panel.locator('.rechenweg__ergebnis [data-kennzahl]')).toHaveText(text);
  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);
});
