import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffne, vorlaeufigInfo } from './hilfen';

// Schritt 10 · R · Berichte und Hochrechnung (docs/PLAN-SCHRITT-10.md). Daten: Beispielhaushalt aus
// dem Kern (vorschau-daten.json › berichte). `&szenario=dezember` spielt den 16.12.2026:
// Monatsbericht November ungelesen, Budget „Lebensmittel“ wird überschritten, Jahresrückblick 2026
// mit vollständigem Vorjahr. Die Vorschau rechnet nichts; sie zeigt die fertigen Berichte des Kerns.

const DEZEMBER = 'zustand=offen&szenario=dezember';

async function auswertungen(page: Page, zusatz = '', breite = 1440, thema: 'light' | 'dark' = 'light'): Promise<void> {
  await page.setViewportSize({ width: breite, height: 1000 });
  await page.emulateMedia({ colorScheme: thema });
  await oeffne(page, `zustand=offen&seite=auswertungen${zusatz}`);
  await page.locator('[data-ansicht="jahresrueckblick"]').waitFor();
}

async function bericht(page: Page, kennung: 'jahresrueckblick' | 'monatsbericht'): Promise<void> {
  await page.locator(`[data-ansicht="${kennung}"]`).click();
  await expect(page.locator(`[data-ansicht="${kennung}"]`)).toHaveAttribute('aria-pressed', 'true');
  await page.locator(`[data-bericht="${kennung === 'jahresrueckblick' ? 'jahr' : 'monat'}"] .kennzahl`).first().waitFor();
}

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({ inhalt: document.documentElement.scrollWidth, fenster: document.documentElement.clientWidth }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

function sammler() {
  const alle: Record<string, Set<string>> = {};
  return {
    alle,
    merken(gefunden: Record<string, string[]>) {
      for (const [name, texte] of Object.entries(gefunden)) texte.forEach((t) => (alle[name] ??= new Set()).add(t));
    },
  };
}

test('Jahresrückblick: fertige Ansicht mit Zahlen, Rechenweg, festem Text und ehrlichem Datenstand', async ({ page }) => {
  await auswertungen(page);
  await bericht(page, 'jahresrueckblick');
  const seite = page.locator('[data-bericht="jahr"]');
  await expect(seite.getByRole('heading', { level: 2, name: 'Jahresrückblick 2026' })).toBeVisible();
  // Ehrlich: vorläufig und „läuft noch“ stehen sichtbar da, nicht hinter „?“ oder zugeklappt.
  await expect(await vorlaeufigInfo(seite.locator('[data-bericht-vorlaeufig]'))).toContainText('Vorläufig: Für Girokonto Lena');
  await page.keyboard.press('Escape');
  await expect(seite.locator('[data-bericht-laeuft]')).toContainText('Das Jahr läuft noch');
  // Vier Kennzahlen aus dem Kern, jede mit Namen und „vorläufig“.
  const karten = seite.locator('.kennzahl');
  await expect(karten).toHaveCount(4);
  await expect(karten.nth(0)).toContainText('Einnahmen');
  await expect(karten.nth(3)).toContainText('Sparquote');
  await expect(karten.nth(3).locator('[data-kennzahl="bericht:jahr:2026:sparquote"]')).toHaveText(/^\d+ %$/);
  await expect(karten.nth(2).locator('.pille--achtung')).toHaveText('vorläufig');
  // Ohne KI: fester Textbaustein, kein „Neu schreiben“.
  await expect(seite.locator('[data-bericht-text]')).toHaveAttribute('data-bericht-text', 'baustein');
  await expect(seite.locator('.bericht__text-inhalt')).toContainText('2026 standen Einnahmen von');
  await expect(seite.locator('[data-bericht-text-hinweis]')).toHaveText('Fester Text – die KI ist aus.');
  await expect(seite.locator('[data-bericht-neu]')).toHaveCount(0);
  // Kein Vorjahr im Beispielhaushalt: Das steht da, statt einer erfundenen Veränderung.
  await expect(seite.locator('[data-bericht-vorjahr-hinweis]')).toHaveText('Kein Vergleich mit 2025: Aus dem Vorjahr gibt es keine Daten.');
  await expect(seite.locator('[data-bericht-bereiche] thead th')).toHaveText(['Bereich', 'Ausgaben', 'Anteil']);
  await expect(seite.locator('[data-bericht-bereiche] tbody tr').first()).toContainText('Wohnen');
  // Die Sparquote öffnet ihren Rechenweg (Dialog, Esc schließt).
  await karten.nth(3).getByRole('button', { name: /Wie gerechnet/ }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('geteilt durch die Einnahmen');
  await expect(panel.locator('[data-kennzahl="bericht:jahr:2026:sparquote"]')).toHaveText(/^\d+ %$/);
  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);
  // In der Kopfleiste steht das Jahr, nicht mehr der Zeitraum der Diagramme.
  await expect(page.locator('[data-bericht-jahr]')).toHaveValue('2026');
  await expect(page.locator('[data-kopf-zeitraum]')).toHaveCount(0);
  // Zurück zu einer Auswertung: Diagramm und Zeitraum sind wieder da.
  await page.locator('[data-ansicht="ausgaben_kategorie"]').click();
  await expect(page.locator('[data-haupt-diagramm] > .aw-diagramm')).toBeVisible();
  await expect(page.locator('[data-kopf-zeitraum]')).toHaveValue('dieses_jahr');
  await expect(page.locator('[data-bericht]')).toHaveCount(0);
});

test('Jahresrückblick im Dezember: Vorjahr je Bereich, Verträge, Einzelausgaben, Jahr wechseln', async ({ page }) => {
  await auswertungen(page, '&szenario=dezember');
  await bericht(page, 'jahresrueckblick');
  const seite = page.locator('[data-bericht="jahr"]');
  await expect(seite.locator('.aw-karte__unter')).toHaveText('01.01.2026 – 31.12.2026 · Stand 16.12.2026');
  // Vorjahr vollständig: Spalten „Vorjahr“ und „Veränderung“, jede Zahl mit Rechenweg.
  await expect(seite.locator('[data-bericht-bereiche] thead th')).toHaveText(['Bereich', 'Ausgaben', 'Anteil', 'Vorjahr', 'Veränderung']);
  const lebensmittel = seite.locator('[data-bericht-bereiche] tbody tr', { hasText: 'Lebensmittel' });
  await expect(lebensmittel.locator('.pille')).toHaveText(/^(mehr|weniger) als im Vorjahr$/);
  // Mindestens ein Bereich war teurer als im Vorjahr und trägt „Achtung“.
  await expect(seite.locator('[data-bericht-bereiche] .pille--achtung').first()).toHaveText('mehr als im Vorjahr');
  await lebensmittel.getByRole('button', { name: /Differenz zum Vorjahr/ }).click();
  await expect(page.locator('[data-seitenpanel] .rechenweg li')).not.toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(seite.locator('[data-bericht-vorjahr-hinweis]')).toHaveCount(0);
  await expect(seite.locator('[data-bericht-vorjahr]')).toContainText('Vorjahr · Überschuss');
  // Bester und schwächster Monat unter dem Verlauf.
  await expect(seite.locator('.bericht__paar', { hasText: 'Höchster Überschuss' })).toBeVisible();
  await expect(seite.locator('.bericht__paar', { hasText: 'Niedrigster Überschuss' })).toBeVisible();
  // Verträge: zugeklappt mit Kurzzeile, mit der Tastatur zu öffnen.
  const vertraege = seite.locator('[data-bericht-vertraege]');
  await expect(vertraege.locator('.abschnitt__kurz')).toHaveText('1 teurer · 1 neu · 1 beendet');
  await vertraege.locator('.abschnitt__knopf').focus();
  await page.keyboard.press('Enter');
  await expect(vertraege).toContainText('39,99 € → 44,99 € seit 25.11.2026');
  await expect(vertraege).toContainText('Zeitung digital');
  await expect(vertraege).toContainText('Ratenkauf Waschtrockner 0 %');
  const einzel = seite.locator('[data-bericht-einzel]');
  await einzel.locator('.abschnitt__knopf').click();
  await expect(einzel.locator('[data-kennzahl="bericht:jahr:2026:erstattungen"]')).toHaveText('140,00 €');
  await expect(einzel.locator('.bericht__zeile')).toHaveCount(5);
  await expect(einzel).not.toContainText('Miete');
  // Jahr in der Kopfleiste wechseln: 2025 hat kein Vorjahr und läuft nicht mehr.
  await page.locator('[data-bericht-jahr]').selectOption('2025');
  await expect(seite.getByRole('heading', { level: 2, name: 'Jahresrückblick 2025' })).toBeVisible();
  await expect(seite.locator('[data-bericht-vorjahr-hinweis]')).toHaveText('Kein Vergleich mit 2024: Aus dem Vorjahr gibt es keine Daten.');
  await expect(seite.locator('[data-bericht-laeuft]')).toHaveCount(0);
});

test('Jahresrückblick: als Tabelle (CSV) und als Bild (PNG) speichern', async ({ page }) => {
  await auswertungen(page, '&szenario=dezember');
  await bericht(page, 'jahresrueckblick');
  const seite = page.locator('[data-bericht="jahr"]');
  // Der Dateiname kommt aus dem Kern (dort geprüft: „Jahresrückblick 2026.csv“); hier zählt der Inhalt.
  const [csv] = await Promise.all([page.waitForEvent('download'), seite.locator('[data-export="csv"]').click()]);
  const tabelle = readFileSync(await csv.path()).toString('utf8');
  expect(tabelle.charCodeAt(0)).toBe(0xfeff);
  expect(tabelle).toContain('Jahresrückblick 2026');
  expect(tabelle).toContain('Sparquote 2026;');
  expect(tabelle).toContain('Bereich;Ausgaben;Anteil;Vorjahr;Differenz');
  expect(tabelle).toContain('Mobilfunk;');
  const [png] = await Promise.all([page.waitForEvent('download'), seite.locator('[data-export="png"]').click()]);
  const bild = readFileSync(await png.path());
  expect(bild.subarray(1, 4).toString('latin1')).toBe('PNG');
  expect(bild.length).toBeGreaterThan(5000);
});

test('Monatsbericht: Plan und Ist wie im Monatsblatt, Abweichungen, Auffälliges, vorläufig', async ({ page }) => {
  await auswertungen(page, '&szenario=dezember');
  await expect(page.locator('[data-ansicht="monatsbericht"]')).toHaveText('Monatsbericht November 2026');
  await bericht(page, 'monatsbericht');
  const seite = page.locator('[data-bericht="monat"]');
  await expect(seite.getByRole('heading', { level: 2, name: 'Monatsbericht November 2026' })).toBeVisible();
  await expect(await vorlaeufigInfo(seite.locator('[data-bericht-vorlaeufig]'))).toContainText('Vorläufig: Für Girokonto Lena');
  await page.keyboard.press('Escape');
  const karten = seite.locator('.kennzahl');
  await expect(karten).toHaveText([/Überschuss/, /Übrig laut Plan/, /Nicht im Plan/]);
  await expect(seite.locator('[data-kennzahl="ueberschuss:2026-11-01:2026-11-30"]')).toHaveText('476,96 €');
  await expect(seite.locator('[data-bericht-plan] tbody tr')).toHaveText([/Einnahmen/, /Feste Ausgaben/, /Budgets/]);
  await expect(seite.locator('[data-bericht-abweichungen] tbody tr').first()).toContainText('Zeitung digital');
  await expect(seite.locator('[data-bericht-abweichungen] tbody tr').first().locator('.pille')).toHaveText('geplant, aber nicht gebucht');
  const auffaellig = seite.locator('[data-bericht-auffaellig]');
  await expect(auffaellig).toContainText('Fitnessstudio Hafenkante');
  await expect(auffaellig).toContainText('neue Lastschrift am 26.11.2026');
  await expect(auffaellig).toContainText('Mobilfunk');
  await expect(seite.locator('.bericht__text-inhalt')).toContainText('Die Zahlen sind vorläufig, weil Kontoauszüge fehlen.');
  // Anderen Monat wählen: Der Oktober ist belegt und nicht vorläufig.
  await page.locator('[data-bericht-monat]').selectOption('2026-10');
  await expect(seite.getByRole('heading', { level: 2, name: 'Monatsbericht Oktober 2026' })).toBeVisible();
  await expect(seite.locator('[data-bericht-vorlaeufig]')).toHaveCount(0);
  // Ein Monat vor dem Plan: ehrlich ohne Plan-Zahlen.
  await page.locator('[data-bericht-monat]').selectOption('2026-08');
  await expect(seite.locator('[data-bericht-ohne-plan]')).toContainText('gibt es keinen Plan');
  await expect(seite.locator('[data-bericht-plan]')).toHaveCount(0);
  // Zum Monatsblatt des Berichtsmonats.
  await page.locator('[data-bericht-monat]').selectOption('2026-11');
  await seite.getByRole('button', { name: 'Zum Monatsblatt →' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Monatsblatt' })).toBeVisible();
  await expect(page.locator('[data-kennzahl="ueberschuss:2026-11-01:2026-11-30"]').first()).toHaveText('476,96 €');
});

test('Start im Dezember: Punkt „Monatsbericht November lesen“ verschwindet nach dem Öffnen', async ({ page }) => {
  await oeffne(page, `${DEZEMBER}&seite=start`);
  const kachel = page.locator('[data-start-kachel="monatsbericht"]');
  await expect(kachel.getByRole('heading', { level: 2 })).toHaveText('Monatsbericht November 2026');
  await expect(kachel.locator('.pille--info')).toHaveText('neu');
  await expect(kachel.locator('.pille--achtung')).toHaveText('vorläufig');
  await expect(kachel.locator('[data-kennzahl="ueberschuss:2026-11-01:2026-11-30"]')).toHaveText('476,96 €');
  await expect(kachel.locator('.bk__punkte li')).toHaveText([
    'Zeitung digital: geplant, aber nicht gebucht',
    'Neue wiederkehrende Zahlung: Fitnessstudio Hafenkante',
    'Teurer geworden: Mobilfunk',
  ]);
  // Ein Punkt in „Zu erledigen“ mit Sprung zum Bericht.
  const liste = page.locator('.aufgaben');
  const alle = page.getByRole('button', { name: /^Alle \d+ zeigen$/ });
  if (await alle.count()) await alle.click();
  const punkt = liste.locator('li', { hasText: 'Monatsbericht November lesen' });
  await expect(punkt).toHaveCount(1);
  await expect(punkt.locator('.pille, .etikett, [class*="etikett"]').first()).toContainText('Bericht');
  await punkt.getByRole('button', { name: /Monatsbericht November lesen/ }).click();
  await punkt.getByRole('button', { name: /Bericht lesen/ }).click();
  const seite = page.locator('[data-bericht="monat"]');
  await expect(seite.getByRole('heading', { level: 2, name: 'Monatsbericht November 2026' })).toBeVisible();
  await expect(page.locator('[data-ansicht="monatsbericht"]')).toHaveAttribute('aria-pressed', 'true');
  // Zurück auf dem Start: Der Punkt ist weg, die Kachel bleibt (ohne „neu“).
  await page.getByRole('navigation', { name: 'Bereiche' }).getByRole('button', { name: /^Start/ }).click();
  await expect(page.locator('[data-start-kachel="monatsbericht"]')).toBeVisible();
  await expect(page.locator('[data-start-kachel="monatsbericht"] .pille--info')).toHaveCount(0);
  const wieder = page.getByRole('button', { name: /^Alle \d+ zeigen$/ });
  if (await wieder.count()) await wieder.click();
  await expect(page.locator('.aufgaben li', { hasText: 'Monatsbericht November lesen' })).toHaveCount(0);
  // Die Kachel selbst führt auch zum Bericht.
  await page.locator('[data-monatsbericht-oeffnen]').click();
  await expect(page.locator('[data-bericht="monat"]').getByRole('heading', { level: 2 })).toHaveText('Monatsbericht November 2026');
});

test('Budgets im Blick: Hochrechnung mit Rechenweg, dieselbe Zahl im Monatsblatt', async ({ page }) => {
  await oeffne(page, `${DEZEMBER}&seite=start`);
  const kachel = page.locator('[data-start-kachel="budgets_im_blick"]');
  await expect(kachel.locator('.bk__unter')).toHaveText('Dezember 2026 · Hochrechnung bis Monatsende');
  const zeile = kachel.locator('.bk__budget', { hasText: /^Lebensmittel(?! bar)/ });
  const hochrechnung = zeile.locator('[data-hochrechnung]');
  await expect(hochrechnung.locator('.hochrechnung__knopf')).toHaveText(/^Bei diesem Tempo: etwa [\d.]+ € von 850 €$/);
  await expect(hochrechnung).toHaveClass(/hochrechnung--ueber/);
  await expect(hochrechnung.locator('.pille--achtung')).toHaveText(/^voraussichtlich etwa [\d.]+ € über dem Budget$/);
  const wert = (await hochrechnung.locator('[data-kennzahl]').textContent()) ?? '';
  const name = (await hochrechnung.locator('[data-kennzahl]').getAttribute('data-kennzahl')) ?? '';
  expect(name).toMatch(/^plan:2026-12:posten:\d+:hochrechnung$/);
  // Ein Budget, das im Rahmen bleibt, hat keine Achtung.
  const bar = kachel.locator('.bk__budget', { hasText: 'Lebensmittel bar' });
  await expect(bar.locator('[data-hochrechnung]')).not.toHaveClass(/hochrechnung--ueber/);
  await expect(bar.locator('.pille')).toHaveCount(0);
  // Rechenweg: bisher + noch erwartet = Hochrechnung.
  await hochrechnung.getByRole('button', { name: /Wie gerechnet/ }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.locator('.rechenweg li').first()).toContainText('Bisher ausgegeben bis 16.12.2026');
  await expect(panel.locator('.rechenweg li').nth(1)).toContainText('Vergleichsmonaten (Juni bis November 2026)');
  await expect(panel.locator(`[data-kennzahl="${name}"]`)).toHaveText(wert);
  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);
  // Gleiche Zahl = gleicher Wert: Start und Monatsblatt.
  const s = sammler();
  s.merken(await kennzahlen(page));
  await kachel.getByRole('button', { name: 'Monatsblatt →' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Monatsblatt' })).toBeVisible();
  const imBlatt = page.locator(`.blatt [data-kennzahl="${name}"]`);
  await expect(imBlatt).toHaveText(wert);
  await expect(page.locator('.blatt [data-hochrechnung]')).toHaveCount(2);
  s.merken(await kennzahlen(page));
  for (const [schluessel, texte] of Object.entries(s.alle)) {
    expect([...texte], `Kennzahl „${schluessel}“ hat überall denselben Text`).toHaveLength(1);
  }
  // Auch im Monatsblatt öffnet die Zahl den Rechenweg.
  await imBlatt.click();
  await expect(page.locator('[data-seitenpanel]')).toContainText('Bisher ausgegeben bis 16.12.2026');
  await page.keyboard.press('Escape');
});

test('gleiche Zahl = gleicher Wert: Berichte, Auswertungen, Monatsblatt und Start', async ({ page }) => {
  const s = sammler();
  await auswertungen(page);
  await bericht(page, 'jahresrueckblick');
  const jahr = await kennzahlen(page);
  s.merken(jahr);
  await bericht(page, 'monatsbericht');
  const monat = await kennzahlen(page);
  s.merken(monat);
  // Fertige Ansicht „Überschuss je Monat“ (Dieses Jahr): dieselben Monatswerte wie im Rückblick.
  await page.locator('[data-ansicht="ueberschuss"]').click();
  await page.locator('[data-haupt-diagramm] > .aw-diagramm').waitFor();
  const auswertung = await kennzahlen(page);
  s.merken(auswertung);
  // Monatsblatt Oktober und November.
  await oeffne(page, 'zustand=offen&seite=plan&reiter=monatsblatt');
  await page.locator('.blatt').first().waitFor();
  const november = await kennzahlen(page);
  s.merken(november);
  await page.getByRole('button', { name: 'Monat zurück' }).first().click();
  await expect(page.locator('[data-kennzahl="ueberschuss:2026-10-01:2026-10-31"]').first()).toBeVisible();
  const oktober = await kennzahlen(page);
  s.merken(oktober);
  await oeffne(page, 'zustand=offen&seite=start');
  await page.locator('[data-start-kachel="monatsbericht"]').waitFor();
  s.merken(await kennzahlen(page));
  for (const [schluessel, texte] of Object.entries(s.alle)) {
    expect([...texte], `Kennzahl „${schluessel}“ hat überall denselben Text`).toHaveLength(1);
  }
  // Die Monatsüberschüsse des Rückblicks sind die des Monatsblatts und der Auswertung.
  for (const [schluessel, blatt] of [
    ['ueberschuss:2026-10-01:2026-10-31', oktober],
    ['ueberschuss:2026-11-01:2026-11-30', november],
  ] as const) {
    expect(jahr[schluessel]?.[0], schluessel).toBeTruthy();
    expect(blatt[schluessel]?.[0]).toBe(jahr[schluessel]?.[0]);
    expect(auswertung[schluessel]?.[0]).toBe(jahr[schluessel]?.[0]);
  }
  // Der Monatsbericht zeigt Plan und Ist der Gruppen mit den Namen des Monatsblatts.
  for (const schluessel of ['plan:2026-10:einnahmen:plan', 'plan:2026-10:budget:ist', 'plan:2026-10:uebrig:plan', 'plan:2026-10:ungeplant']) {
    expect(monat[schluessel]?.[0], schluessel).toBeTruthy();
    expect(oktober[schluessel]?.[0], schluessel).toBe(monat[schluessel]?.[0]);
  }
});

test('Begleittext mit KI: im Hintergrund geschrieben, geprüft; fremde Zahl → fester Text mit Grund', async ({ page }) => {
  await auswertungen(page, '&szenario=dezember&ki=1');
  await bericht(page, 'jahresrueckblick');
  const jahr = page.locator('[data-bericht="jahr"]');
  // Erst der feste Text mit Status, dann der Text der KI – die Seite bleibt bedienbar.
  await expect(jahr.locator('[data-bericht-text="ki"]')).toBeVisible();
  await expect(jahr.locator('.bericht__text-inhalt')).toContainText('blieb unter dem Strich ein Überschuss von');
  await expect(jahr.locator('[data-bericht-text-hinweis]')).toHaveText('Von der KI formuliert, jede Zahl gegengeprüft.');
  // Jede Zahl des Textes steht auch als Kennzahl im Bericht.
  const text = (await jahr.locator('.bericht__text-inhalt').textContent()) ?? '';
  const ueberschuss = (await jahr.locator('[data-kennzahl="ueberschuss:2026-01-01:2026-12-31"]').first().textContent()) ?? '';
  const sparquote = (await jahr.locator('[data-kennzahl="bericht:jahr:2026:sparquote"]').textContent()) ?? '';
  expect(text).toContain(ueberschuss);
  expect(text).toContain(sparquote);
  // „Neu schreiben“ gibt es nur mit KI; währenddessen ist der Knopf gesperrt.
  const neu = jahr.locator('[data-bericht-neu]');
  await neu.click();
  await expect(neu).toBeDisabled();
  await expect(jahr.locator('[data-bericht-text-hinweis]')).toContainText('Die KI schreibt gerade');
  await expect(neu).toBeEnabled();
  await expect(jahr.locator('[data-bericht-text="ki"]')).toBeVisible();
  // Monatsbericht: Die KI nennt eine selbst gerechnete Zahl – verworfen, fester Text, Grund sichtbar.
  await bericht(page, 'monatsbericht');
  const monat = page.locator('[data-bericht="monat"]');
  await expect(monat.locator('[data-bericht-text-hinweis]')).toHaveText(
    'Fester Text – die KI nannte Zahlen, die nicht im Bericht stehen; ihre Antwort wurde verworfen.',
  );
  await expect(monat.locator('[data-bericht-text]')).toHaveAttribute('data-bericht-text', 'baustein');
  await expect(monat.locator('.bericht__text-inhalt')).toContainText('Im November blieben 476,96 € übrig.');
  await expect(monat.locator('.bericht__text-inhalt')).not.toContainText('123,45');
});

test('Start anpassen: Kacheln „Monatsbericht“ und „Budgets im Blick“ ausblenden', async ({ page }) => {
  await oeffne(page, `${DEZEMBER}&seite=start`);
  // Beide Kacheln der Berichte stehen da (die Kachel „Aufgefallen“ lädt sich selbst und kommt je nach Zeitpunkt dazu).
  await expect(page.locator('[data-start-kachel="monatsbericht"]')).toBeVisible();
  await expect(page.locator('[data-start-kachel="budgets_im_blick"]')).toBeVisible();
  await page.locator('[data-start-anpassen-knopf]').click();
  const dialog = page.locator('[data-start-anpassen]');
  await dialog.locator('[data-kachel="monatsbericht"] input[type="checkbox"]').uncheck();
  await dialog.getByRole('button', { name: 'Speichern' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator('[data-start-kachel="monatsbericht"]')).toHaveCount(0);
  await expect(page.locator('[data-start-kachel="budgets_im_blick"]')).toBeVisible();
});

test('Beispielhaushalt am 30.11.: Monatsbericht Oktober gelesen, Budgets am Monatsende', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=start');
  const kachel = page.locator('[data-start-kachel="monatsbericht"]');
  await expect(kachel.getByRole('heading', { level: 2 })).toHaveText('Monatsbericht Oktober 2026');
  await expect(kachel.locator('.pille')).toHaveCount(0);
  await expect(page.locator('.aufgaben li', { hasText: 'Monatsbericht' })).toHaveCount(0);
  await expect(page.locator('[data-start-kachel="budgets_im_blick"] .bk__unter')).toHaveText('November 2026 · Stand am Monatsende');
});

test.describe('Bilder', () => {
  for (const [name, breite, thema] of [
    ['', 1440, 'light'],
    ['-dunkel', 1440, 'dark'],
    ['-900', 900, 'light'],
  ] as const) {
    test(`Jahresrückblick${name}`, async ({ page }) => {
      await auswertungen(page, '&szenario=dezember', breite, thema);
      await bericht(page, 'jahresrueckblick');
      await page.locator('[data-bericht-diagramm] .aw-diagramm').waitFor();
      await ohneUeberlauf(page, 'Jahresrückblick');
      await expect(page).toHaveScreenshot(`bericht-jahr${name}.png`, { fullPage: true });
    });

    test(`Monatsbericht${name}`, async ({ page }) => {
      await auswertungen(page, '&szenario=dezember', breite, thema);
      await bericht(page, 'monatsbericht');
      await ohneUeberlauf(page, 'Monatsbericht');
      await expect(page).toHaveScreenshot(`bericht-monat${name}.png`, { fullPage: true });
    });

    test(`Start im Dezember${name}`, async ({ page }) => {
      await page.setViewportSize({ width: breite, height: 1000 });
      await page.emulateMedia({ colorScheme: thema });
      await oeffne(page, `${DEZEMBER}&seite=start`);
      await page.locator('[data-start-kachel="budgets_im_blick"]').waitFor();
      // „Zu erledigen“ lädt für sich: warten, bis Liste und Zähler in der Seitenleiste stehen.
      await page.getByRole('button', { name: /^Alle \d+ zeigen$/ }).waitFor();
      // Im schmalen Fenster ist die Seitenleiste eingeklappt.
      if (breite >= 1000) await expect(page.getByRole('navigation', { name: 'Bereiche' }).getByRole('button', { name: /^Start – \d+ offen/ })).toBeVisible();
      await ohneUeberlauf(page, 'Start');
      await expect(page).toHaveScreenshot(`bericht-start${name}.png`, { fullPage: true });
    });

    test(`Monatsblatt mit Hochrechnung${name}`, async ({ page }) => {
      await page.setViewportSize({ width: breite, height: 1000 });
      await page.emulateMedia({ colorScheme: thema });
      await oeffne(page, `${DEZEMBER}&seite=plan&reiter=monatsblatt`);
      await page.locator('.blatt [data-hochrechnung]').first().waitFor();
      await ohneUeberlauf(page, 'Monatsblatt');
      await expect(page).toHaveScreenshot(`bericht-monatsblatt${name}.png`, { fullPage: true });
    });
  }

  test('Jahresrückblick mit Text der KI', async ({ page }) => {
    await auswertungen(page, '&szenario=dezember&ki=1');
    await bericht(page, 'jahresrueckblick');
    await expect(page.locator('[data-bericht-text="ki"]')).toBeVisible();
    await expect(page.locator('[data-bericht="jahr"] .aw-karte').first()).toHaveScreenshot('bericht-jahr-ki.png');
  });
});
