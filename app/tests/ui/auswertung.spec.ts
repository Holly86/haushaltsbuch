import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffne, oeffneSeite } from './hilfen';

// Schritt 7 · A · Auswertungen und Dashboard (docs/PLAN-SCHRITT-7.md). Daten: Beispielhaushalt aus
// dem Kern (vorschau-daten.json › auswertung). Die Vorschau rechnet nichts; sie zeigt die fertigen
// Ergebnisse des Kerns. Gespeichert wird nur bis zum Neuladen.

const DIAGRAMM = '[data-haupt-diagramm] > .aw-diagramm';

async function auswertungen(page: Page, breite = 1440, thema: 'light' | 'dark' = 'light'): Promise<void> {
  await page.setViewportSize({ width: breite, height: 1000 });
  await page.emulateMedia({ colorScheme: thema });
  await oeffne(page, 'zustand=offen&seite=auswertungen');
  await page.locator(DIAGRAMM).waitFor();
}

async function ansicht(page: Page, kennung: string): Promise<void> {
  await page.locator(`[data-ansicht="${kennung}"]`).click();
  await expect(page.locator(`[data-ansicht="${kennung}"]`)).toHaveAttribute('aria-pressed', 'true');
  await page.locator(DIAGRAMM).waitFor();
}

async function zeitraum(page: Page, wert: string): Promise<void> {
  await page.locator('[data-kopf-zeitraum]').selectOption(wert);
  await expect(page.locator('[data-kopf-zeitraum]')).toHaveValue(wert);
  const text = (await page.locator('[data-kopf-zeitraum] option:checked').textContent()) ?? '';
  // Warten, bis das neue Ergebnis da ist (der Untertitel nennt den Zeitraum).
  await expect(page.locator('.aw-karte__unter')).toContainText(text.match(/\((.*)\)/)?.[1] ?? text);
}

test('Seite: fertige Ansichten links, Ring mit Summe, Hinweise sichtbar', async ({ page }) => {
  await auswertungen(page);
  await expect(page.getByRole('heading', { level: 1, name: 'Auswertungen' })).toBeVisible();
  const liste = page.getByRole('navigation', { name: 'Auswertungen' });
  for (const titel of ['Ausgaben nach Kategorie', 'Einnahmen und Ausgaben', 'Kontostand im Verlauf', 'Kategorien im Verlauf', 'Größte Gegenparteien', 'Barabhebungen', 'Abos und Versicherungen']) {
    await expect(liste.getByRole('button', { name: titel })).toBeVisible();
  }
  await expect(page.locator(DIAGRAMM)).toHaveAttribute('data-darstellung', 'ring');
  await expect(page.locator('.aw-ring__summe')).toHaveText(/^−[\d.]+,\d\d €$/);
  // Ehrlich: vorläufig und ohne Kategorie stehen sichtbar da, nicht hinter „?“.
  await expect(page.locator('.aw-hinweise .hinweis--achtung')).toContainText('Vorläufig');
  await expect(page.locator('.aw-hinweise')).toContainText('ohne Kategorie');
  // Kopfleiste: Zeitraum (und im breiten Fenster Konto und Person).
  await expect(page.locator('[data-kopf-zeitraum]')).toHaveValue('dieses_jahr');
  // Die Frage ist immer da, auch ohne KI – mit Hinweis.
  await expect(page.getByLabel('Was möchten Sie wissen?')).toBeVisible();
  await expect(page.locator('[data-ki-hinweis]')).toContainText('Die KI ist aus');
});

test('gleiche Zahl = gleicher Wert: Auswertungen, Buchungen und Start', async ({ page }) => {
  await auswertungen(page);
  await zeitraum(page, 'dieser_monat');
  await expect(page.locator('.aw-karte__unter')).toContainText('November 2026');
  const alle: Record<string, Set<string>> = {};
  const merken = (gefunden: Record<string, string[]>) => {
    for (const [name, texte] of Object.entries(gefunden)) texte.forEach((t) => (alle[name] ??= new Set()).add(t));
  };
  const auswertung = await kennzahlen(page);
  merken(auswertung);
  await ansicht(page, 'einnahmen_ausgaben');
  await page.locator('.aw-werte summary').click();
  merken(await kennzahlen(page));
  await ansicht(page, 'kategorie_verlauf');
  merken(await kennzahlen(page));

  await oeffne(page, 'zustand=offen&seite=geld&reiter=buchungen');
  await page.locator('[data-buchung-zeile]').first().waitFor();
  const buchungen = await kennzahlen(page);
  merken(buchungen);

  // Ausgaben und Einnahmen des Monats: derselbe Name, derselbe Text.
  const ausgaben = Object.keys(buchungen).find((k) => k.startsWith('ausgaben:2026-11-01:2026-11-30'));
  expect(ausgaben).toBeTruthy();
  expect(auswertung[ausgaben ?? '']?.[0]).toBe(buchungen[ausgaben ?? '']?.[0]);
  for (const [name, texte] of Object.entries(alle)) {
    expect([...texte], `Kennzahl „${name}“ hat überall denselben Text`).toHaveLength(1);
  }

  // Kontostand heute = „Auf allen Konten“ auf dem Start.
  await oeffneSeite(page, 'start');
  const start = await kennzahlen(page);
  await auswertungen(page);
  await ansicht(page, 'kontostand');
  const stand = await kennzahlen(page);
  expect(stand['auf_allen_konten']?.[0]).toBe(start['auf_allen_konten']?.[0]);
});

test('Klick auf einen Wert zeigt die Buchungen im Dialog, der Wert öffnet den Rechenweg', async ({ page }) => {
  await auswertungen(page);
  await zeitraum(page, 'dieser_monat');
  const zeile = page.locator('.aw-liste__wert').filter({ hasText: 'Lebensmittel' }).first();
  const betrag = (await zeile.locator('[data-kennzahl]').textContent()) ?? '';
  await zeile.click();
  const dialog = page.locator('[data-wert-dialog]');
  await expect(dialog.getByRole('heading', { name: 'Lebensmittel' })).toBeVisible();
  await expect(dialog.locator('.kennzahl [data-kennzahl]')).toHaveText(betrag);
  const anzahl = Number(((await dialog.locator('.kennzahl__unter').textContent()) ?? '').match(/(\d+) Buchung/)?.[1]);
  await expect(dialog.locator('[data-buchung]')).toHaveCount(anzahl);
  // Rechenweg: Klick auf den Wert, Ergebnis mit demselben Namen und Text.
  await dialog.getByRole('button', { name: /Wert: .* – Wie gerechnet\?/ }).click();
  await expect(dialog.locator('.rechenweg__ergebnis [data-kennzahl]')).toHaveText(betrag);
  // Eine Zeile springt zur Buchung in Geld › Buchungen.
  const id = await dialog.locator('[data-buchung]').first().getAttribute('data-buchung');
  await dialog.locator('[data-buchung]').first().click();
  await expect(page.getByRole('heading', { level: 1, name: 'Buchungen' })).toBeVisible();
  expect(page.url()).toContain(`id=${id}`);
});

test('Kategorie aufklappen zeigt Unterkategorien; auch sie öffnen ihre Buchungen', async ({ page }) => {
  await auswertungen(page);
  const auf = page.getByRole('button', { name: 'Wohnen: Unterkategorien aufklappen' });
  await auf.click();
  await expect(page.getByRole('button', { name: 'Wohnen: Unterkategorien zuklappen' })).toHaveAttribute('aria-expanded', 'true');
  const miete = page.locator('.aw-liste__unter .aw-liste__wert').filter({ hasText: 'Miete' });
  await expect(miete).toBeVisible();
  await expect(miete.locator('.aw-liste__anteil')).toHaveText(/%$/);
  await miete.click();
  await expect(page.locator('[data-wert-dialog]').getByRole('heading', { name: 'Wohnen › Miete' })).toBeVisible();
  await expect(page.locator('[data-wert-dialog] [data-buchung]').first()).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-wert-dialog]')).toHaveCount(0);
});

test('Darstellung umschalten: Balken, Tabelle, Linie; Tastatur öffnet einen Wert', async ({ page }) => {
  await auswertungen(page);
  const umschalter = page.getByRole('group', { name: 'Darstellung' });
  await umschalter.getByRole('button', { name: 'Tabelle' }).click();
  await expect(page.locator(DIAGRAMM)).toHaveAttribute('data-darstellung', 'tabelle');
  await expect(page.locator('.aw-tabelle tfoot [data-kennzahl]')).toHaveText((await page.locator('.aw-kennzahlen [data-kennzahl]').first().textContent()) ?? '');
  await umschalter.getByRole('button', { name: 'Balken' }).click();
  await expect(page.locator(DIAGRAMM)).toHaveAttribute('data-darstellung', 'balken');

  await ansicht(page, 'einnahmen_ausgaben');
  await expect(page.locator('.aw-legende')).toContainText('Einnahmen');
  await umschalter.getByRole('button', { name: 'Linie' }).click();
  await expect(page.locator(DIAGRAMM)).toHaveAttribute('data-darstellung', 'linie');
  // Jeder Punkt ist mit der Tastatur erreichbar und beschriftet.
  const punkt = page.locator('.aw-achsen [role="button"]').filter({ has: page.locator('circle') }).last();
  await expect(punkt).toHaveAttribute('aria-label', /November 2026 · Ausgaben: −/);
  await punkt.focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-wert-dialog]').getByRole('heading', { name: 'November 2026 · Ausgaben' })).toBeVisible();
});

test('Kontostand: ein Punkt zeigt den Rechenweg statt Buchungen', async ({ page }) => {
  await auswertungen(page);
  await ansicht(page, 'kontostand');
  await expect(page.locator(DIAGRAMM)).toHaveAttribute('data-darstellung', 'linie');
  await page.locator('.aw-achsen [role="button"]').last().click();
  const dialog = page.locator('[data-wert-dialog]');
  await expect(dialog.getByRole('heading', { name: 'Wie gerechnet?' })).toBeVisible();
  await expect(dialog.getByRole('heading', { name: 'Buchungen' })).toHaveCount(0);
  await expect(dialog.locator('.rechenweg__ergebnis [data-kennzahl="auf_allen_konten"]')).toBeVisible();
});

test('Frage mit vorbereiteter KI-Antwort: Filter-Chips änderbar, „Auf den Start legen“', async ({ page }) => {
  await auswertungen(page);
  await page.getByRole('button', { name: 'Was habe ich dieses Jahr für Tanken ausgegeben, je Monat?' }).click();
  await expect(page.locator('[data-antwort]')).toContainText('gerechnet');
  await expect(page.locator('#' + (await page.locator('.aw-karte h2').getAttribute('id')))).toHaveText('Ausgaben für Tanken je Monat');
  const chips = page.locator('[data-filter-chips]');
  await expect(chips).toContainText('Kategorie: Mobilität › Tanken');
  await expect(page.locator(DIAGRAMM)).toHaveAttribute('data-darstellung', 'balken');
  // Ein Chip lässt sich ändern: „je Monat“ → „nach Kategorie“ (Vorschau: nächstliegende vorbereitete Auswertung mit Hinweis).
  await chips.getByRole('combobox', { name: /Aufteilung/ }).selectOption('kategorie');
  await expect(page.locator(DIAGRAMM)).toHaveAttribute('data-darstellung', 'ring');
  await page.getByRole('button', { name: 'Was habe ich dieses Jahr für Tanken ausgegeben, je Monat?' }).click();
  await expect(chips).toContainText('Kategorie: Mobilität › Tanken');

  await page.getByRole('button', { name: 'Auf den Start legen' }).click();
  const dialog = page.locator('[data-auf-start]');
  await expect(dialog.getByLabel('Titel der Kachel')).toHaveValue('Tanken je Monat');
  await expect(dialog.locator('.knopf--haupt')).toHaveCount(1);
  await dialog.getByRole('button', { name: 'Auf den Start legen' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator('.meldung')).toContainText('„Tanken je Monat“ liegt jetzt auf dem Start.');
  await page.locator('.meldung').getByRole('button', { name: 'Zum Start →' }).click();
  const kachel = page.locator('[data-start-auswertung]');
  await expect(kachel.getByRole('heading', { name: 'Tanken je Monat' })).toBeVisible();
  await expect(kachel.locator('[data-kennzahl]').first()).toHaveText(/^−[\d.]+,\d\d €$/);
  // Gespeichert erscheint es auch links in der Liste der Auswertungen.
  await kachel.getByRole('button', { name: 'Öffnen →' }).click();
  await expect(page.locator('[data-gespeichert]')).toHaveAttribute('aria-pressed', 'true');
});

test('Frage ohne vorbereitete Antwort und ohne KI: ehrlicher Satz, nichts erfunden', async ({ page }) => {
  await auswertungen(page);
  await page.getByLabel('Was möchten Sie wissen?').fill('Wie wird das Wetter?');
  await page.getByRole('button', { name: 'Fragen' }).click();
  await expect(page.locator('[data-antwort]')).toContainText('keine vorbereitete Antwort');
  // Die bisherige Auswertung bleibt stehen.
  await expect(page.locator(DIAGRAMM)).toBeVisible();
  // Stichworte ohne KI (vorbereitet): „Tanken 2026 je Monat“.
  await page.getByRole('button', { name: 'Tanken 2026 je Monat' }).click();
  await expect(page.locator('[data-antwort]')).toContainText('Nach Stichworten erkannt');
  await expect(page.locator('[data-filter-chips]')).toContainText('Kategorie: Mobilität › Tanken');
});

test('Start anpassen: Kachel ausblenden und wieder zeigen', async ({ page }) => {
  await oeffneSeite(page, 'start');
  await expect(page.locator('.start__konten')).toBeVisible();
  await page.getByRole('button', { name: 'Start anpassen …' }).click();
  const dialog = page.locator('[data-start-anpassen]');
  await expect(dialog.getByRole('group', { name: 'Kennzahlen oben' }).or(dialog.locator('section[aria-label="Kennzahlen oben"]'))).toBeVisible();
  await dialog.locator('[data-kachel="konten"]').getByRole('checkbox').uncheck();
  await dialog.getByRole('button', { name: 'Auf allen Konten nach unten' }).click();
  await dialog.getByRole('button', { name: 'Speichern' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator('.meldung')).toContainText('Der Start ist neu angeordnet.');
  await expect(page.locator('.start__konten')).toHaveCount(0);
  await expect(page.locator('.start__kennzahlen .kennzahl__titel').first()).not.toHaveText('Auf allen Konten');
  await page.getByRole('button', { name: 'Start anpassen …' }).click();
  await page.getByRole('button', { name: 'Standard wiederherstellen' }).click();
  await expect(page.locator('.start__konten')).toBeVisible();
  await expect(page.locator('.start__kennzahlen .kennzahl__titel').first()).toHaveText('Auf allen Konten');
});

test('900 px: kein seitliches Überlaufen, Konto und Person als Chips', async ({ page }) => {
  await auswertungen(page, 900);
  for (const kennung of ['ausgaben_kategorie', 'einnahmen_ausgaben', 'kontostand', 'kategorie_verlauf', 'gegenparteien']) {
    await ansicht(page, kennung);
    const masse = await page.evaluate(() => [document.documentElement.scrollWidth, document.documentElement.clientWidth]);
    expect(masse[0], kennung).toBeLessThanOrEqual(masse[1] ?? 0);
  }
  await expect(page.locator('[data-filter-chips]').getByRole('combobox', { name: /Konto/ })).toBeVisible();
});

test.describe('Bildvergleich Auswertungen', () => {
  test('auswertung-ring', async ({ page }) => {
    await auswertungen(page);
    await page.getByRole('button', { name: 'Wohnen: Unterkategorien aufklappen' }).click();
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('auswertung-ring.png', { fullPage: true });
  });

  test('auswertung-ring-dunkel', async ({ page }) => {
    await auswertungen(page, 1440, 'dark');
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('auswertung-ring-dunkel.png', { fullPage: true });
  });

  test('auswertung-einnahmen-ausgaben-900', async ({ page }) => {
    await auswertungen(page, 900);
    await ansicht(page, 'einnahmen_ausgaben');
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('auswertung-einnahmen-ausgaben-900.png', { fullPage: true });
  });

  test('auswertung-gestapelt-dunkel', async ({ page }) => {
    await auswertungen(page, 1440, 'dark');
    await ansicht(page, 'kategorie_verlauf');
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('auswertung-gestapelt-dunkel.png', { fullPage: true });
  });

  test('auswertung-wert-dialog', async ({ page }) => {
    await auswertungen(page);
    await page.locator('.aw-liste__wert').filter({ hasText: 'Kinder' }).first().click();
    await page.locator('[data-wert-dialog] [data-buchung]').first().waitFor();
    await expect(page).toHaveScreenshot('auswertung-wert-dialog.png');
  });

  test('start-anpassen', async ({ page }) => {
    await oeffneSeite(page, 'start');
    await page.getByRole('button', { name: 'Start anpassen …' }).click();
    await expect(page).toHaveScreenshot('start-anpassen.png');
  });
});
