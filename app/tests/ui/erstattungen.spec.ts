import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffne, oeffneSeite } from './hilfen';

// Schritt 9 · G: Erstattungen und Rücksendungen dem Kauf zuordnen (Geld › Buchungen, Zu erledigen).

async function buchungen(page: Page, breite = 1440): Promise<void> {
  await page.setViewportSize({ width: breite, height: 900 });
  await oeffne(page, 'zustand=offen&seite=geld&reiter=buchungen');
  await page.locator('[data-buchung-zeile]').first().waitFor();
}

function zeile(page: Page, text: string) {
  return page.locator('[data-buchung-zeile]').filter({ hasText: text }).first();
}

async function oeffnen(page: Page, text: string): Promise<void> {
  await zeile(page, text).click();
  await page.locator('[data-seitenpanel]').waitFor();
}

test.describe('Bildvergleich', () => {
  test('erstattung-kauf', async ({ page }) => {
    await buchungen(page);
    await oeffnen(page, 'Bestellung 2 Artikel');
    await page.mouse.move(700, 890);
    await expect(page.locator('[data-seitenpanel]')).toHaveScreenshot('erstattung-kauf.png');
  });

  test('erstattung-waehlen-dunkel-schmal', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await buchungen(page, 900);
    await zeile(page, 'Buchversand Beispiel').filter({ hasText: 'Gutschrift' }).click();
    await page.locator('[data-erstattung-verbinden]').click();
    await page.mouse.move(10, 890);
    await expect(page).toHaveScreenshot('erstattung-waehlen-dunkel-schmal.png');
    // Nichts läuft seitlich über.
    const breit = await page.evaluate(() => document.documentElement.scrollWidth);
    expect(breit).toBeLessThanOrEqual(900);
  });
});

test('Erstattung: Zeichen in der Liste, Kategorie des Kaufs an der Gutschrift', async ({ page }) => {
  await buchungen(page);
  const gut = zeile(page, 'Gutschrift Rücksendung 10-4471');
  await expect(gut.locator('[data-erstattung="gutschrift"]')).toContainText('Erstattung');
  await expect(gut.locator('.bu-pille')).toHaveText('Persönliches › Kleidung');
  await expect(zeile(page, 'Bestellung 2 Artikel').locator('[data-erstattung="teilweise"]')).toContainText('teils erstattet');
  await expect(zeile(page, 'Bestellung 10-4471').locator('[data-erstattung="erstattet"]')).toContainText('erstattet');
  // Ausgeschrieben für Vorleseprogramme.
  await expect(zeile(page, 'Bestellung 2 Artikel').locator('.nur-vorlesen').last()).toHaveText(
    'teilweise erstattet: 30,00 € von 80,00 €',
  );
});

test('Erstattung: Kauf mit Teilrücksendung zeigt Gutschrift, Rest netto mit Rechenweg und Lösen', async ({ page }) => {
  await buchungen(page);
  await oeffnen(page, 'Bestellung 2 Artikel');
  const abschnitt = page.locator('[data-angabe-erstattung]');
  await expect(abschnitt).toContainText('Teilweise erstattet: 30,00 € von 80,00 €');
  await expect(abschnitt.locator('[data-erstattung-gutschriften] li')).toHaveCount(1);
  await expect(abschnitt).toContainText('Gutschrift vom 17.11.2026 · Sportversand Beispiel');
  await expect(abschnitt).toContainText('Vorschlag bestätigt');
  // Die Zahl ist selbst der Knopf zum Rechenweg.
  await abschnitt.getByRole('button', { name: /Kauf nach Erstattungen: −50,00 €/ }).click();
  await expect(page.locator('.rechenweg')).toContainText('davon erstattet: Gutschrift vom 17.11.2026');
  await expect(page.locator('.rechenweg__ergebnis')).toContainText('−50,00 €');
  await page.locator('[data-seitenpanel]').getByRole('button', { name: 'Zurück', exact: true }).click();
  // Lösen schließt den Dialog und meldet mit „Rückgängig“.
  await abschnitt.getByRole('button', { name: /^Lösen: Gutschrift vom 17.11.2026/ }).click();
  await expect(page.locator('[data-seitenpanel]')).toHaveCount(0);
  const meldung = page.locator('[data-meldung-art]').last();
  await expect(meldung).toContainText('Vorschau');
  await expect(meldung.getByRole('button', { name: 'Rückgängig' })).toBeVisible();
});

test('Erstattung: automatisch verbundene Gutschrift – Herkunft sichtbar, Kategorie nicht änderbar', async ({ page }) => {
  await buchungen(page);
  await oeffnen(page, 'Gutschrift Rücksendung 10-4471');
  const abschnitt = page.locator('[data-angabe-erstattung]');
  await expect(abschnitt).toContainText('Gehört zum Kauf vom 03.11.2026 · Modeversand Beispiel');
  await expect(abschnitt).toContainText('automatisch verbunden · zählt in „Persönliches › Kleidung“, nicht als Einnahme');
  await expect(page.getByRole('button', { name: 'Kategorie ändern' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Aufteilen' })).toHaveCount(0);
  await expect(abschnitt.locator('[data-erstattung-loesen]')).toBeVisible();
  // Tastatur: Escape schließt.
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-seitenpanel]')).toHaveCount(0);
});

test('Erstattung: Gutschrift ohne Kauf – Käufe zur Wahl, ein Klick verbindet', async ({ page }) => {
  await buchungen(page);
  await zeile(page, 'Buchversand Beispiel').filter({ hasText: 'Gutschrift' }).click();
  await page.locator('[data-seitenpanel]').waitFor();
  await expect(page.locator('[data-angabe-erstattung]')).toContainText('Es gibt passende Käufe derselben Gegenpartei.');
  await page.locator('[data-erstattung-verbinden]').click();
  const gruppe = page.getByRole('group', { name: 'Kauf wählen' });
  await expect(gruppe.getByRole('heading', { name: 'Gleiche Gegenpartei' })).toBeVisible();
  await expect(gruppe.locator('[data-erstattung-kandidat]').nth(0)).toContainText('13.11.2026 · Buchversand Beispiel');
  await expect(gruppe.locator('[data-erstattung-kandidat]').nth(1)).toContainText('09.11.2026 · Buchversand Beispiel');
  await gruppe.locator('[data-erstattung-kandidat]').nth(0).click();
  await expect(page.locator('[data-seitenpanel]')).toHaveCount(0);
  await expect(page.locator('[data-meldung-art]').last()).toContainText('Vorschau');
});

test('Erstattung: viele Ausgaben zur Wahl – das Suchfeld grenzt ein, auch ältere Käufe sind erreichbar', async ({ page }) => {
  await buchungen(page);
  await zeile(page, 'Buchversand Beispiel').filter({ hasText: 'Gutschrift' }).click();
  const panel = page.locator('[data-seitenpanel]');
  await panel.locator('[data-erstattung-verbinden]').click();
  // Gleiche Gegenpartei zuerst; von den weiteren Ausgaben stehen zwölf da, der Rest hinter dem Suchfeld.
  await expect(panel.getByRole('heading', { name: 'Gleiche Gegenpartei' })).toBeVisible();
  await expect(panel.locator('[data-erstattung-mehr]')).toContainText('weitere – mit dem Suchfeld eingrenzen');
  await expect(panel.locator('[data-erstattung-kandidat]')).toHaveCount(14);
  // Ein Kauf aus dem Oktober (älter als die gezeigten Zeilen) ist über die Suche erreichbar.
  await panel.locator('[data-erstattung-suche]').fill('hausverwaltung');
  await expect(panel.locator('[data-erstattung-kandidat]').first()).toContainText('Hausverwaltung Beispiel');
  await expect(panel.locator('[data-erstattung-mehr]')).toHaveCount(0);
  await panel.locator('[data-erstattung-suche]').fill('gibt es nicht');
  await expect(panel.locator('[data-erstattung-kandidat]')).toHaveCount(0);
  await expect(panel).toContainText('Nichts gefunden für „gibt es nicht“.');
  await page.keyboard.press('Escape');
});

test('Erstattung: Filter „Gutschrift ohne Kauf“ und „erstattet“', async ({ page }) => {
  await buchungen(page);
  await page.getByRole('button', { name: /^Filter/ }).click();
  await page.getByLabel('Erstattung', { exact: true }).selectOption('ohne_kauf');
  await expect(page.locator('[data-erstattung-hinweis]')).toContainText('1 Eingang im November 2026, der nach einer Erstattung aussieht');
  await expect(page.locator('[data-buchung-zeile]')).toHaveCount(1);
  await expect(zeile(page, 'Buchversand Beispiel')).toContainText('+25,00 €');
  await page.getByLabel('Erstattung', { exact: true }).selectOption('erstattet');
  await expect(page.locator('[data-buchung-zeile]')).toHaveCount(6);
  await expect(page.locator('.bu-filter__zahl')).toHaveText('1');
  await page.getByRole('button', { name: 'Filter zurücksetzen' }).click();
  await expect(page.locator('[data-buchung-zeile]')).toHaveCount(50);
});

test('Erstattung: Vorschlag in „Zu erledigen“ mit Ein-Klick-Antworten und Sprung', async ({ page }) => {
  await oeffneSeite(page, 'start');
  const karte = page.locator('[data-zu-erledigen]');
  await karte.locator('[data-aufgabe]').first().waitFor();
  const alle = karte.getByRole('button', { name: /^Alle \d+ zeigen$/ });
  if ((await alle.count()) > 0) await alle.click();
  const aufgabe = karte.locator('[data-aufgabe]', { hasText: 'Buchversand Beispiel' });
  await expect(aufgabe.locator('.aufgabe__etikett')).toHaveText('Erstattung?');
  await expect(aufgabe).toContainText('Gutschrift 25,00 € von Buchversand Beispiel – zu welchem Kauf gehört sie?');
  await aufgabe.locator('.aufgabe__zeile').click();
  for (const name of ['Kauf vom 13.11.', 'Kauf vom 09.11.', 'Keine Erstattung', 'Andere Buchung wählen']) {
    await expect(aufgabe.getByRole('button', { name })).toBeVisible();
  }
  await aufgabe.getByRole('button', { name: 'Andere Buchung wählen' }).click();
  await page.locator('[data-seitenpanel]').waitFor();
  await expect(page.locator('[data-angabe-erstattung]')).toBeVisible();
});

test('Erstattung: gleiche Zahl, gleicher Wert auf Buchungen und Start', async ({ page }) => {
  await buchungen(page);
  const liste = await kennzahlen(page);
  for (const werte of Object.values(liste)) expect(new Set(werte).size).toBe(1);
});
