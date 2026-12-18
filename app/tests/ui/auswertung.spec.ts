import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffne, oeffneSeite, awHinweise, vorlaeufigInfo } from './hilfen';

// Schritt 7 · A · Auswertungen und Dashboard (docs/PLAN-SCHRITT-7.md). Daten: Beispielhaushalt aus
// dem Kern (vorschau-daten.json › auswertung). Die Vorschau rechnet nichts; sie zeigt die fertigen
// Ergebnisse des Kerns. Gespeichert wird nur bis zum Neuladen.

const DIAGRAMM = '[data-haupt-diagramm] > .aw-diagramm';

async function auswertungen(page: Page, breite = 1440, thema: 'light' | 'dark' = 'light'): Promise<void> {
  await page.setViewportSize({ width: breite, height: 1000 });
  await page.emulateMedia({ colorScheme: thema });
  await oeffne(page, 'zustand=offen&seite=auswertungen');
  // Einstieg der Seite ist „Ausgaben durchsehen“; diese Tests gelten der Ansicht mit Diagramm.
  await page.locator('[data-ansicht="ausgaben_kategorie"]').click();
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
  // Ehrlich: „vorläufig“ steht als Zeichen an der Summe (Kurzinfo = der Satz aus dem Kern), „ohne
  // Kategorie“ als Hinweis – beides sichtbar, nicht hinter „?“.
  await expect(page.locator('.kennzahl [data-vorlaeufig]').first()).toHaveText(/vorläufig/);
  await expect(await vorlaeufigInfo(page.locator('.kennzahl .vl').first())).toContainText('Vorläufig');
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-aw-hinweise]')).toContainText('ohne Kategorie');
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
  // Eine aufgeteilte Buchung steht mit jedem passenden Teil da; gezählt wird sie einmal.
  await expect(dialog.locator('[data-buchung]').first()).toBeVisible();
  const ids = await dialog.locator('[data-buchung]').evaluateAll((z) => z.map((e) => e.getAttribute('data-buchung')));
  expect(new Set(ids).size).toBe(anzahl);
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
  await page.getByRole('button', { name: 'Fragen', exact: true }).click();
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

// ── Auswertungen, Start und eine Wahrheit ────────────────────────────────────────────────────

const UEBERSCHUSS_NOV = 'ueberschuss:2026-11-01:2026-11-30';

test('eine Wahrheit: Überschuss gleich in Monatsblatt, Auswertungen und Start; „Übrig laut Plan“ heißt anders', async ({ page }) => {
  // Monatsblatt: zwei Kacheln mit verschiedenen Namen, beide mit Rechenweg; „Nicht im Plan“ sichtbar.
  await oeffne(page, 'zustand=offen&seite=plan&reiter=monatsblatt');
  const oben = page.locator('.blatt-oben');
  await expect(oben.locator('.kennzahl__titel')).toHaveText(['Übrig laut Plan', 'Überschuss bisher']);
  await expect(oben).toContainText('Einnahmen − Ausgaben aller Buchungen');
  await expect(oben).not.toContainText('aus den Buchungen');
  const ueberschuss = await oben.locator(`[data-kennzahl="${UEBERSCHUSS_NOV}"]`).innerText();
  const plan = await oben.locator('[data-kennzahl="plan:2026-11:uebrig:plan"]').innerText();
  expect(ueberschuss).not.toBe(plan);
  await oben.getByRole('button', { name: /^Überschuss bisher: .* – Wie gerechnet\?$/ }).click();
  const weg = page.locator('[data-seitenpanel]');
  await expect(weg.locator('.rechenweg')).toContainText('Einnahmen');
  await expect(weg.locator('.rechenweg')).toContainText('Ausgaben');
  await page.keyboard.press('Escape');
  await oben.getByRole('button', { name: /^Übrig laut Plan: .* – Wie gerechnet\?$/ }).click();
  await expect(weg.locator('.rechenweg')).toContainText('minus feste Ausgaben laut Plan');
  await page.keyboard.press('Escape');
  const ungeplant = page.locator('[data-blatt-gruppe="ungeplant"]');
  await expect(ungeplant).toContainText('Nicht im Plan');
  await expect(ungeplant.locator('[data-kennzahl="plan:2026-11:ungeplant"]')).toHaveText(/^−[\d.]+,\d\d €$/);
  await ungeplant.locator('.abschnitt__knopf').click();
  await expect(ungeplant.locator('.rechenweg')).toContainText('Überschuss aus allen Buchungen');
  const monatsblatt = await kennzahlen(page);

  // Auswertungen: „Überschuss je Monat“, November – derselbe Name, derselbe Text.
  await auswertungen(page);
  await ansicht(page, 'ueberschuss');
  await page.locator('.aw-werte summary').click();
  const auswertung = await kennzahlen(page);
  expect(auswertung[UEBERSCHUSS_NOV]?.[0]).toBe(ueberschuss);
  // Kein September mit erfundenen 0,00 € (der 30.09. ist nur der Anfangssaldo).
  await expect(page.locator('.aw-werte')).not.toContainText('September 2026');

  // Start: „Übrig laut Plan“, darunter „Überschuss bisher“ mit eigenem Rechenweg.
  await oeffneSeite(page, 'start');
  const kachel = page.locator('.start__kennzahlen .kennzahl').filter({ hasText: 'Übrig laut Plan' });
  await expect(kachel.locator(`[data-kennzahl="plan:2026-11:uebrig:plan"]`)).toHaveText(plan);
  await expect(kachel.locator(`[data-kennzahl="${UEBERSCHUSS_NOV}"]`)).toHaveText(ueberschuss);
  await kachel.getByRole('button', { name: /^Überschuss bisher: .* – Wie gerechnet\?$/ }).click();
  await expect(page.locator('[data-seitenpanel] .rechenweg')).toContainText('Ausgaben');
  await page.keyboard.press('Escape');
  const start = await kennzahlen(page);
  for (const [name, texte] of Object.entries({ ...monatsblatt, ...auswertung, ...start })) {
    const alle = new Set([...(monatsblatt[name] ?? []), ...(auswertung[name] ?? []), ...(start[name] ?? []), ...texte]);
    expect([...alle], `Kennzahl „${name}“ hat überall denselben Text`).toHaveLength(1);
  }
});

test('„vorläufig“ mit einer Regel: nur Girokonto Lena – in Kopfleiste, Konten und Auswertungen', async ({ page }) => {
  await auswertungen(page);
  await expect(page.locator('.datenstand')).toContainText('1 Konto vorläufig');
  await expect(page.locator('.kennzahl .vl')).toHaveCount(1);
  const achtung = await vorlaeufigInfo(page.locator('.kennzahl .vl'));
  await expect(achtung).toContainText('Girokonto Lena');
  await expect(achtung).not.toContainText('Tagesgeld');
  await page.keyboard.press('Escape');
  // Der schwächere Fall steht als Hinweis da, zusammengefasst.
  await expect((await awHinweise(page)).locator('.hw--hinweis').filter({ hasText: 'Noch nicht durch Kontoauszüge belegt' })).toBeVisible();
});

test('„ohne Kategorie“: „Zuordnen →“ springt in die Buchungen mit Filter', async ({ page }) => {
  await auswertungen(page);
  await zeitraum(page, 'dieser_monat');
  const hinweis = page.locator('[data-aw-hinweise] .hw').filter({ hasText: 'ohne Kategorie' });
  await expect(hinweis).not.toContainText('Geld › Buchungen');
  await hinweis.getByRole('button', { name: 'Zuordnen →' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Buchungen' })).toBeVisible();
  const zeilen = page.locator('[data-buchung-zeile]');
  await expect(zeilen).toHaveCount(1);
  await expect(zeilen.first()).toContainText('ohne Kategorie');
  await expect(page.getByLabel('Zeitraum').first().locator('option:checked')).toHaveText('November 2026');
});

test('„+ Kategorie“ bietet nur Kategorien passend zur Kennzahl an', async ({ page }) => {
  await auswertungen(page);
  const plus = page.locator('[data-filter-chips]').getByRole('combobox', { name: /\+ Kategorie/ });
  await expect(plus.locator('option', { hasText: 'Lebensmittel' }).first()).toBeAttached();
  await expect(plus.locator('option', { hasText: /^Gehalt$/ })).toHaveCount(0);
  await expect(plus.locator('option', { hasText: 'Kindergeld' })).toHaveCount(0);
});

test('900 px: Zeitraum über der Seite, Datenstand in der Kopfleiste ganz lesbar', async ({ page }) => {
  await auswertungen(page, 900);
  await expect(page.locator('#kopf-kontext [data-kopf-zeitraum]')).toHaveCount(0);
  await expect(page.locator('.kopf-kontext-seite [data-kopf-zeitraum]')).toBeVisible();
  const pille = page.locator('.datenstand');
  await expect(pille).toHaveText(/1 Konto vorläufig/);
  const abgeschnitten = await pille.evaluate((e) => e.scrollWidth > e.clientWidth + 1);
  expect(abgeschnitten).toBe(false);
});

test('Start: Konten mit Bankzeichen statt Punkt, „vorläufig“ bleibt als Wort', async ({ page }) => {
  await oeffneSeite(page, 'start');
  const konten = page.locator('.start__konten .kontozeile');
  await expect(konten.first().locator('[data-bankzeichen]')).toBeVisible();
  expect(await konten.locator('[data-bankzeichen]').count()).toBe(await konten.count());
  await expect(page.locator('.start__konten .punkt')).toHaveCount(0);
  await expect(konten.filter({ hasText: 'Girokonto Lena' }).locator('.kontozeile__achtung')).toContainText('vorläufig');
});

async function kachelAufDenStart(page: Page, breite: number, thema: 'light' | 'dark'): Promise<void> {
  await auswertungen(page, breite, thema);
  await page.getByRole('button', { name: 'Auf den Start legen' }).click();
  const dialog = page.locator('[data-auf-start]');
  await dialog.getByRole('button', { name: 'Auf den Start legen' }).click();
  await page.locator('.meldung').getByRole('button', { name: 'Zum Start →' }).click();
  await page.locator('[data-start-auswertung] .aw-kleinlegende').waitFor();
  await page.mouse.move(5, 5);
}

test('Start-Kachel einer Auswertung: Legende mit Anteil und Betrag, keine Zahl im kleinen Ring', async ({ page }) => {
  await kachelAufDenStart(page, 1440, 'light');
  const kachel = page.locator('[data-start-auswertung]');
  await expect(kachel.locator('.aw-ring__summe')).toHaveCount(0);
  const zeilen = kachel.locator('.aw-kleinlegende__zeile');
  expect(await zeilen.count()).toBeGreaterThanOrEqual(3);
  await expect(zeilen.first()).toContainText('Wohnen');
  await expect(zeilen.first()).toContainText('%');
  await expect(zeilen.first().locator('[data-kennzahl]')).toHaveText(/^−[\d.]+,\d\d €$/);
  // Die Legende ist bedienbar: ein Eintrag öffnet die Buchungen dazu.
  await zeilen.first().click();
  await expect(page.locator('[data-wert-dialog]')).toBeVisible();
});

test.describe('Bildvergleich Start-Kachel', () => {
  for (const [name, breite, thema] of [
    ['start-kachel-auswertung', 1440, 'light'],
    ['start-kachel-auswertung-dunkel', 1440, 'dark'],
    ['start-kachel-auswertung-900', 900, 'light'],
  ] as const) {
    test(name, async ({ page }) => {
      await kachelAufDenStart(page, breite, thema);
      await expect(page.locator('[data-start-auswertung]')).toHaveScreenshot(`${name}.png`, { maxDiffPixelRatio: 0.02 });
    });
  }
});
