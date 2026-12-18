import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffne, awHinweise, exportWaehlen } from './hilfen';

// Schritt 8 · S · Auswertungen ausbauen: Schlagwörter (Buchungsdialog, Mehrfachauswahl, Filter),
// „Nicht im Plan“ als Liste, Vorjahresvergleich und Export. Daten: Beispielhaushalt aus dem Kern
// (vorschau-daten.json). Die Vorschau rechnet nichts; Änderungen gelten bis zum Neuladen, Dateien
// kommen als Download des Browsers statt über den Datei-Dialog des Programms.

const DIAGRAMM = '[data-haupt-diagramm] > .aw-diagramm';

async function buchungen(page: Page, angaben = '', breite = 1440): Promise<void> {
  await page.setViewportSize({ width: breite, height: 900 });
  await oeffne(page, `zustand=offen&seite=geld&reiter=buchungen${angaben}`);
  await page.locator('[data-buchung-zeile]').first().waitFor();
}

function zeile(page: Page, name: string) {
  return page.locator('[data-buchung-zeile]').filter({ hasText: name }).first();
}

async function auswertungen(page: Page, kennung?: string, breite = 1440): Promise<void> {
  await page.setViewportSize({ width: breite, height: 1000 });
  await oeffne(page, 'zustand=offen&seite=auswertungen');
  // Einstieg der Seite ist „Ausgaben durchsehen“; diese Tests gelten der Ansicht mit Diagramm.
  await page.locator('[data-ansicht="ausgaben_kategorie"]').click();
  await page.locator(DIAGRAMM).waitFor();
  if (kennung) {
    await page.locator(`[data-ansicht="${kennung}"]`).click();
    await expect(page.locator(`[data-ansicht="${kennung}"]`)).toHaveAttribute('aria-pressed', 'true');
    await page.locator(DIAGRAMM).waitFor();
  }
}

async function herunterladen(page: Page, ausloesen: () => Promise<void>): Promise<{ name: string; inhalt: Buffer }> {
  const [download] = await Promise.all([page.waitForEvent('download'), ausloesen()]);
  const pfad = await download.path();
  return { name: download.suggestedFilename(), inhalt: readFileSync(pfad) };
}

test('Liste: Schlagwörter an den Zeilen, Filter „Schlagwort“ zeigt nur diese Buchungen', async ({ page }) => {
  await buchungen(page);
  await expect(zeile(page, 'Kinderflohmarkt').locator('[data-schlagwoerter]')).toContainText('Weihnachten 2026');
  await expect(zeile(page, 'REWE Markt').locator('[data-schlagwoerter]')).toHaveCount(0);
  await page.getByRole('button', { name: /^Filter/ }).click();
  await page.getByLabel('Schlagwort').selectOption({ label: 'Geburtstag Lena' });
  // Zwei ganze Buchungen und der Einkauf vom 11.11., bei dem nur ein Teil (40,00 €) das Schlagwort trägt.
  await expect(page.locator('[data-buchung-zeile]')).toHaveCount(3);
  await expect(page.locator('.bu-fuss')).toContainText('3 von 100 Buchungen');
  await expect(page.locator('.bu-fuss [data-kennzahl^="ausgaben:"]')).toHaveText('−179,95 €');
  // Die Summe trägt den Filter im Namen (gleiche Zahl = gleicher Wert).
  await expect(page.locator('.bu-fuss [data-kennzahl$="|schlagwort=2"], .bu-fuss [data-kennzahl*="|schlagwort="]').first()).toBeVisible();
});

test('Buchungsdialog: Schlagwörter ändern, Vorschlag übernehmen, speichern schließt mit Meldung', async ({ page }) => {
  await buchungen(page);
  await zeile(page, 'Kino und Essen').click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.locator('[data-angabe-schlagwoerter]')).toContainText('keine');
  await dialog.getByRole('button', { name: 'Schlagwörter ändern' }).click();
  const feld = dialog.getByLabel('Schlagwörter', { exact: true });
  await expect(feld).toBeFocused();
  await feld.fill('ausflug');
  await feld.press('Enter');
  await feld.fill('Kinoabend, Familie');
  await expect(dialog.locator('.bu-schlagwort')).toHaveCount(3);
  await dialog.getByRole('button', { name: 'Kinoabend entfernen' }).click();
  await expect(dialog.locator('.bu-schlagwort')).toHaveText(['ausflug', 'Familie'].map((t) => new RegExp(t)));
  // Ohne KI: ehrlicher Satz, nichts wird gesetzt.
  await dialog.getByRole('button', { name: 'Vorschlag der KI' }).click();
  await expect(dialog.locator('[data-sw-ki-antwort]')).toContainText('Die KI ist aus.');
  await dialog.getByRole('button', { name: 'Speichern' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator('.meldung').last()).toContainText('Schlagwörter gespeichert: ausflug, Familie.');
  await expect(zeile(page, 'Kino und Essen').locator('[data-schlagwoerter]')).toContainText('ausflug');
});

test('KI schlägt Schlagwörter nur vor – übernommen wird von Hand', async ({ page }) => {
  await buchungen(page, '&ki=1');
  await zeile(page, 'Spielwaren Beispiel').click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('button', { name: 'Schlagwörter ändern' }).click();
  await dialog.getByRole('button', { name: 'Vorschlag der KI' }).click();
  const antwort = dialog.locator('[data-sw-ki-antwort]');
  await expect(antwort).toContainText('Vorschlag der KI – übernehmen Sie, was passt.');
  // Unbrauchbares aus der Antwort („Geschenke, Familie“) ist verworfen.
  await expect(antwort.getByRole('button')).toHaveText(['+ Weihnachten 2026']);
  await expect(dialog.locator('.bu-schlagwort')).toHaveCount(0);
  await antwort.getByRole('button', { name: '+ Weihnachten 2026' }).click();
  await expect(dialog.locator('.bu-schlagwort')).toHaveCount(1);
  await expect(antwort.getByRole('button')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  // Ohne „Speichern“ bleibt die Buchung ohne Schlagwort.
  await expect(zeile(page, 'Spielwaren Beispiel').locator('[data-schlagwoerter]')).toHaveCount(0);
});

test('Mehrfachauswahl: Schlagwort an mehrere Buchungen vergeben und wieder entfernen', async ({ page }) => {
  await buchungen(page);
  await page.locator('[data-auswaehlen]').click();
  await expect(page.locator('[data-mehrfach]')).toContainText('Keine ausgewählt');
  await zeile(page, 'Tankstelle Nord').click();
  await zeile(page, 'Kino und Essen').click();
  await expect(zeile(page, 'Kino und Essen')).toHaveAttribute('aria-pressed', 'true');
  // Ein Klick wählt aus, statt die Buchung zu öffnen.
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.locator('[data-mehrfach]')).toContainText('2 ausgewählt');
  const leiste = page.locator('[data-mehrfach]');
  await leiste.getByLabel('Schlagwort').fill('Ausflug Harz');
  await leiste.getByRole('button', { name: 'Vergeben' }).click();
  await expect(page.locator('.meldung').last()).toContainText('„Ausflug Harz“ an 2 Buchungen vergeben.');
  await expect(zeile(page, 'Kino und Essen').locator('[data-schlagwoerter]')).toContainText('Ausflug Harz');
  await leiste.getByLabel('Schlagwort').fill('Ausflug Harz');
  await leiste.getByRole('button', { name: 'Entfernen' }).click();
  await expect(zeile(page, 'Kino und Essen').locator('[data-schlagwoerter]')).toHaveCount(0);
  await leiste.getByRole('button', { name: 'Fertig' }).click();
  await expect(page.locator('[data-mehrfach]')).toHaveCount(0);
  await zeile(page, 'Kino und Essen').click();
  await expect(page.getByRole('dialog')).toBeVisible();
});

test('Nicht im Plan: Sprung aus dem Monatsblatt, gleiche Zahl in Liste und Monatsblatt', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await oeffne(page, 'zustand=offen&seite=plan&reiter=monatsblatt');
  const gruppe = page.locator('[data-blatt-gruppe="ungeplant"]');
  await gruppe.waitFor();
  const imBlatt = await kennzahlen(page);
  const name = Object.keys(imBlatt).find((k) => k.endsWith(':ungeplant'));
  expect(name).toBeTruthy();
  await gruppe.locator('.abschnitt__knopf').click();
  await page.locator('[data-sprung-nicht-im-plan]').click();
  const karte = page.locator('[data-nicht-im-plan]');
  await expect(karte).toBeVisible();
  await expect(page.locator('[data-filter-plan]')).toHaveValue('ohne');
  await expect(page.locator('[data-buchung-zeile]').first()).toBeVisible();
  // Gleiche Zahl: Name und Text wie im Monatsblatt.
  await expect(karte.locator(`[data-kennzahl="${name}"]`)).toHaveText(imBlatt[name!]![0]!);
  // Keine Umbuchung in der Liste.
  await expect(page.locator('[data-buchung-zeile] .bu-pille--umbuchung')).toHaveCount(0);
  // Die Summen der Liste tragen den Filter im Namen.
  await expect(page.locator('.bu-fuss [data-kennzahl$="|plan=ohne"]')).toHaveCount(2);
});

test('Export: Buchungsliste und Auswertung als CSV (deutsch, centgenau aus dem Kern)', async ({ page }) => {
  await buchungen(page);
  const liste = await herunterladen(page, () => page.locator('[data-als-tabelle]').click());
  expect(liste.name).toBe('Buchungen November 2026.csv');
  const text = liste.inhalt.toString('utf8');
  expect(text.charCodeAt(0)).toBe(0xfeff);
  expect(text).toContain('Datum;Gegenpartei;Verwendungszweck;Kategorie;Schlagwörter;Konto;Stand;Betrag (Euro);Notiz');
  expect(text).toMatch(/28\.11\.2026;Kinderflohmarkt;bar;Kinder;Weihnachten 2026;Bargeld;gebucht;-61,00;/);
  await expect(page.locator('.meldung').last()).toContainText('als Download im Browser gespeichert');

  await auswertungen(page, 'einnahmen_ausgaben');
  const tabelle = await herunterladen(page, () => exportWaehlen(page, 'csv'));
  expect(tabelle.name).toMatch(/^Einnahmen und Ausgaben je Monat 2026\.csv$/);
  const t = tabelle.inhalt.toString('utf8');
  expect(t).toContain('Monat;Einnahmen (Euro);Ausgaben (Euro);vorläufig');
  // Die Summe in der CSV ist dieselbe Zahl wie auf der Seite (nur ohne Tausenderpunkt und €).
  const ausgaben = (await page.locator('.aw-kennzahlen [data-kennzahl^="ausgaben:"]').first().textContent()) ?? '';
  expect(t).toContain(`;${ausgaben.replace(/\./g, '').replace(' €', '').replace('−', '-')}`);
});

test('Export: Diagramm als Bild (PNG und SVG) mit Datenstand und „vorläufig“, Balken auch, Tabelle mit sichtbarem Grund', async ({ page }) => {
  await auswertungen(page, 'einnahmen_ausgaben');
  const png = await herunterladen(page, () => exportWaehlen(page, 'png'));
  expect(png.name).toBe('Einnahmen und Ausgaben je Monat 2026.png');
  expect(png.inhalt.subarray(1, 4).toString('latin1')).toBe('PNG');
  const svg = await herunterladen(page, () => exportWaehlen(page, 'svg'));
  const s = svg.inhalt.toString('utf8');
  expect(s).toContain('<svg');
  expect(s).toContain('Einnahmen und Ausgaben je Monat');
  expect(s).not.toContain('var(--');
  // Ein weitergegebenes Bild sagt, was vorläufig ist und wie alt die Daten sind (Texte aus dem Kern).
  expect(s).toContain('Datenstand 30.11.2026');
  expect(s).toContain('Schraffiert = vorläufig');
  expect(s).toContain('Vorläufig: Für Girokonto Lena');
  await page.locator('.aw-umschalter__knopf', { hasText: 'Linie' }).click();
  await expect(page.locator(DIAGRAMM)).toHaveAttribute('data-darstellung', 'linie');
  const linie = (await herunterladen(page, () => exportWaehlen(page, 'svg'))).inhalt.toString('utf8');
  expect(linie).toContain('Hohler Punkt = vorläufig');
  await page.locator('.aw-umschalter__knopf', { hasText: 'Tabelle' }).click();
  await page.locator('[data-export-menue]').click();
  await expect(page.locator('[data-export="png"]')).toBeDisabled();
  await expect(page.locator('[data-export="png"]')).toContainText('als CSV');
});

test('Export: Bild immer hell, Balken als Bild, Schraffur erklärt', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await auswertungen(page, 'schlagwoerter');
  await expect(page.locator(DIAGRAMM)).toHaveAttribute('data-darstellung', 'balken');
  await page.locator('[data-export-menue]').click();
  await expect(page.locator('[data-export="svg"]')).toBeEnabled();
  await expect(page.locator('[data-export="svg"]')).not.toContainText('als CSV');
  await page.keyboard.press('Escape');
  const s = (await herunterladen(page, () => exportWaehlen(page, 'svg'))).inhalt.toString('utf8');
  // Heller Grund (weiß) statt der dunklen Kartenfläche, obwohl das Programm dunkel ist.
  expect(s).toMatch(/<rect width="100%" height="100%" fill="rgb\(255, 255, 255\)"/);
  // Jede Zeile der Liste steht im Bild, mit Betrag aus dem Kern.
  for (const name of ['Weihnachten 2026', 'Herbstferien 2026', 'Geburtstag Lena', 'ohne Schlagwort']) expect(s).toContain(name);
  const betrag = (await page.locator(`${DIAGRAMM} .aw-liste__betrag .zahl`).first().textContent()) ?? '';
  expect(s).toContain(betrag);
  expect(s).toContain('Schraffiert = vorläufig');
  expect(s).toContain('url(#bild-schraffur)');
  expect(s).toContain('Datenstand 30.11.2026');
  const png = await herunterladen(page, () => exportWaehlen(page, 'png'));
  expect(png.inhalt.subarray(1, 4).toString('latin1')).toBe('PNG');
});

test('Auswertungen: nach Schlagwort, im Vergleich, „+ Schlagwort“ und „mit Vorjahr“', async ({ page }) => {
  await auswertungen(page, 'schlagwoerter');
  const diagramm = page.locator(DIAGRAMM);
  await expect(diagramm).toHaveAttribute('data-darstellung', 'balken');
  for (const name of ['Weihnachten 2026', 'Herbstferien 2026', 'Geburtstag Lena', 'ohne Schlagwort']) {
    await expect(diagramm.locator('.aw-liste__name', { hasText: name })).toBeVisible();
  }
  await auswertungen(page, 'schlagwoerter_vergleich');
  await expect(await awHinweise(page)).toContainText('ohne Schlagwort');
  await expect(page.locator('.aw-legende')).toContainText('Weihnachten 2026');

  await auswertungen(page, 'ausgaben_kategorie');
  await page.locator('[data-plus-schlagwort]').selectOption('Herbstferien 2026');
  await expect(page.locator('[data-chip-schlagwort="Herbstferien 2026"]')).toBeVisible();
  await expect(page.locator('.aw-karte .karte__titel')).toContainText('Schlagwort „Herbstferien 2026“');
  await page.getByRole('button', { name: 'Schlagwort: Herbstferien 2026 entfernen' }).click();
  await expect(page.locator('[data-chip-schlagwort]')).toHaveCount(0);

  // Vorjahr: ehrlich leer (die Beispielkonten beginnen am 30.09.2026), kein Ring.
  await page.locator('[data-vorjahr]').click();
  await expect(page.locator('[data-vorjahr]')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('[data-vorjahr]')).toContainText('mit Vorjahr (2025)');
  await expect(await awHinweise(page)).toContainText('Für das Vorjahr (2025) gibt es noch keine Daten');
  await expect(page.locator('[data-vorjahr-erklaerung]')).toContainText('Differenz = Zeitraum minus Vorjahr');
  await expect(page.locator('.aw-umschalter__knopf', { hasText: 'Ring' })).toHaveCount(0);
});

test.describe('Bildvergleich', () => {
  test('schlagwoerter-dialog', async ({ page }) => {
    await buchungen(page);
    await zeile(page, 'Restaurant Am Markt').click();
    await page.getByRole('dialog').getByRole('button', { name: 'Schlagwörter ändern' }).click();
    await page.getByRole('dialog').getByLabel('Schlagwörter', { exact: true }).blur();
    await expect(page.getByRole('dialog')).toHaveScreenshot('schlagwoerter-dialog.png');
  });

  test('schlagwoerter-auswertung-dunkel', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await auswertungen(page, 'schlagwoerter_vergleich');
    await expect(page.locator('.aw-karte')).toHaveScreenshot('schlagwoerter-auswertung-dunkel.png');
  });

  test('nicht-im-plan-900', async ({ page }) => {
    await buchungen(page, '', 900);
    await page.getByRole('button', { name: /^Filter/ }).click();
    await page.locator('[data-filter-plan]').selectOption('ohne');
    await page.locator('[data-nicht-im-plan]').waitFor();
    await page.locator('[data-auswaehlen]').click();
    await zeile(page, 'Kinderflohmarkt').click();
    const breite = await page.evaluate(() => document.documentElement.scrollWidth);
    expect(breite).toBeLessThanOrEqual(900);
    await expect(page).toHaveScreenshot('nicht-im-plan-900.png');
  });
});
