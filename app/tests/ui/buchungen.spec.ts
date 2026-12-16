import { expect, test, type Page } from '@playwright/test';
import { gruppeOeffnen, kennzahlen, oeffne, unterseite, kopfPerson } from './hilfen';

// AP3 · Geld › Buchungen und Einstellungen › Kategorien und Regeln.

async function buchungen(page: Page, breite = 1440): Promise<void> {
  await page.setViewportSize({ width: breite, height: 900 });
  await oeffne(page, 'zustand=offen&seite=geld&reiter=buchungen');
  await page.locator('[data-buchung-zeile]').first().waitFor();
  await page.locator('.bu-fuss').waitFor();
}

/** Klappt den Abschnitt „Je Kategorie …“ auf (Summen je Kategorie). */
async function kategorienOeffnen(page: Page): Promise<void> {
  const knopf = page.getByRole('region', { name: 'Summen je Kategorie' }).locator('.abschnitt__knopf');
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
  await page.locator('.bu-summen__zeile').first().waitFor();
}

async function kategorienUndRegeln(page: Page): Promise<void> {
  await oeffne(page, 'zustand=offen&seite=einstellungen&reiter=kategorien-und-regeln');
  await page.locator('[data-kategorie-zeile]').first().waitFor();
}

function zeile(page: Page, name: string) {
  return page.locator('[data-buchung-zeile]').filter({ hasText: name }).first();
}

test.describe('Bildvergleich', () => {
  test('buchungen', async ({ page }) => {
    await buchungen(page);
    await page.mouse.move(700, 890);
    await expect(page).toHaveScreenshot('buchungen.png');
  });

  test('buchungen-panel', async ({ page }) => {
    await buchungen(page);
    await zeile(page, 'Elektro Beispiel GmbH').click();
    await page.locator('[data-seitenpanel]').waitFor();
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.mouse.move(700, 890);
    await expect(page).toHaveScreenshot('buchungen-panel.png');
  });

  test('kategorien-und-regeln', async ({ page }) => {
    await kategorienUndRegeln(page);
    await expect(page).toHaveScreenshot('kategorien-und-regeln.png');
  });
});

test('Buchungen: Liste zeigt Kategorien, Umbuchungen und die Summenzeile', async ({ page }) => {
  await buchungen(page);
  await expect(unterseite(page, 'Buchungen')).toHaveAttribute('aria-current', 'page');
  await expect(page.getByLabel('Zeitraum')).toHaveValue('2026-11');
  await expect(zeile(page, 'Elektro Beispiel GmbH')).toContainText('Wohnen › Reparatur');
  await expect(zeile(page, 'Fitnessstudio Hafenkante').locator('.bu-pille--ohne')).toHaveText('ohne Kategorie');
  await expect(zeile(page, 'Umbuchung an Tagesgeld')).toContainText('Umbuchung');
  await expect(page.locator('.bu-fuss')).toContainText('55 von 100 Buchungen, davon 2 vorgemerkt');
  // Der Erklärsatz steht hinter dem „?“ an der Summenzeile.
  await page.getByRole('button', { name: 'Erklärung: Einnahmen und Ausgaben' }).click();
  await expect(page.locator('.bu-fuss')).toContainText('Umbuchungen zwischen eigenen Konten zählen nicht mit.');
  // Liste in voller Breite: kein Seitenteil daneben, Kategorie bricht nicht um.
  const breite = await page.locator('section[aria-label="Buchungen"]').evaluate((e) => e.getBoundingClientRect().width);
  expect(breite).toBeGreaterThan(1100);
  const pille = zeile(page, 'Kita Sonnenschein').locator('.bu-pille');
  expect(await pille.evaluate((e) => e.getBoundingClientRect().height)).toBeLessThan(30);
});

test('Buchungen: weitere Filter hinter „Filter ▾“, Person in der Kopfleiste', async ({ page }) => {
  await buchungen(page);
  const knopf = page.getByRole('button', { name: /^Filter [▾▴]/ });
  await expect(knopf).toHaveAttribute('aria-expanded', 'false');
  await expect(page.getByRole('search', { name: 'Buchungen filtern' })).toHaveCount(0);
  await knopf.click();
  const filter = page.getByRole('search', { name: 'Buchungen filtern' });
  await expect(filter.getByLabel('Konto')).toBeVisible();
  await expect(filter.getByLabel('Kategorie')).toBeVisible();
  await expect(filter.getByLabel('Text')).toBeFocused();
  await filter.getByLabel('Konto').selectOption({ label: 'Bargeld' });
  await expect(knopf).toContainText('1');
  // Warten, bis die gefilterte Liste da ist (der Zähler am Knopf steht schon vorher).
  const konten = page.locator('[data-buchung-zeile] .bu-konto');
  await expect(konten.first()).toHaveText('Bargeld');
  await expect(konten.filter({ hasNotText: /^Bargeld$/ })).toHaveCount(0);
  await filter.getByRole('button', { name: 'Filter zurücksetzen' }).click();
  await expect(page.locator('.bu-fuss')).toContainText('55 von 100 Buchungen');
  // Person steht oben in der Kopfleiste, im Filter-Menü (Schritt 10 · A).
  const person = await kopfPerson(page);
  await person.selectOption('person:1');
  await expect(person).toHaveValue('person:1');
});

test('Buchungen: Monat in der Kopfleiste gilt auch im Monatsblatt', async ({ page }) => {
  await buchungen(page);
  const kopf = page.locator('#kopf-kontext');
  await expect(kopf.getByLabel('Zeitraum')).toHaveValue('2026-11');
  await kopf.getByRole('button', { name: 'Monat zurück' }).click();
  await expect(kopf.getByLabel('Zeitraum')).toHaveValue('2026-10');
  await gruppeOeffnen(page, 'plan');
  await unterseite(page, 'Monatsblatt').click();
  await expect(page.locator('#kopf-kontext [data-monat-titel]')).toHaveText('Oktober 2026');
  await page.locator('#kopf-kontext').getByRole('button', { name: 'Monat vor' }).click();
  await expect(page.locator('#kopf-kontext [data-monat-titel]')).toHaveText('November 2026');
  await gruppeOeffnen(page, 'geld');
  await unterseite(page, 'Buchungen').click();
  await expect(page.locator('#kopf-kontext').getByLabel('Zeitraum')).toHaveValue('2026-11');
});

test('Buchungen: Klick auf eine Kategoriesumme filtert die Liste, nochmal Klick zeigt alle', async ({ page }) => {
  await buchungen(page);
  await kategorienOeffnen(page);
  const summe = page.locator('.bu-summen__zeile').filter({ hasText: 'Lebensmittel' });
  const betrag = (await summe.locator('[data-kennzahl]').textContent()) ?? '';
  await summe.click();
  await expect(summe).toHaveAttribute('aria-pressed', 'true');
  const zeilen = page.locator('[data-buchung-zeile] .bu-pille');
  await expect(zeilen.first()).toContainText('Lebensmittel');
  // Die aufgeteilte Buchung (ein Teil Lebensmittel) steht mit „aufgeteilt“ dabei.
  const texte = await zeilen.allTextContents();
  for (const text of texte) {
    expect(text.startsWith('Lebensmittel') || text === 'aufgeteilt').toBe(true);
  }
  expect(texte).toContain('aufgeteilt');
  // Ausgaben der gefilterten Liste = Summe der Kategorie.
  await expect(page.locator('.bu-fuss [data-kennzahl^="ausgaben:"]')).toHaveText(betrag);
  await page.getByRole('button', { name: 'Alle zeigen' }).click();
  await expect(page.locator('.bu-fuss')).toContainText('55 von 100 Buchungen');
});

test('Buchungen: Monat zurück und vor', async ({ page }) => {
  await buchungen(page);
  await page.getByRole('button', { name: 'Monat zurück' }).click();
  await expect(page.getByLabel('Zeitraum')).toHaveValue('2026-10');
  await expect(page.locator('.bu-fuss')).toContainText('45 von 100 Buchungen');
  await expect(page.locator('.abschnitt__titel').filter({ hasText: 'Oktober 2026' })).toBeVisible();
  await page.getByRole('button', { name: 'Monat vor' }).click();
  await expect(page.getByLabel('Zeitraum')).toHaveValue('2026-11');
});

test('Buchungen: Dialog zeigt Herkunft der Kategorie, Bearbeiten im Dialog, Esc schließt', async ({ page }) => {
  await buchungen(page);
  await zeile(page, 'Elektro Beispiel GmbH').click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Elektro Beispiel GmbH');
  await expect(panel).toContainText('automatisch per Regel „Elektro Beispiel“');
  await expect(panel).toContainText('−480,00 €');
  // Liste bleibt sichtbar.
  await expect(zeile(page, 'Elektro Beispiel GmbH')).toHaveAttribute('aria-expanded', 'true');

  await panel.getByRole('button', { name: 'Kategorie ändern' }).click();
  await expect(panel.getByRole('combobox', { name: /^Kategorie/ })).toHaveValue(/\d+/);
  await expect(panel.getByText('Künftig immer so für „Elektro Beispiel GmbH“')).toBeVisible();
  await expect(panel.getByRole('button', { name: 'Regeln ansehen →' })).toBeVisible();
  // Beim Bearbeiten ist „Speichern“ der eine rote Knopf, unten in der Fußleiste.
  await expect(panel.locator('.dialog__fuss .knopf--haupt')).toHaveText('Speichern');
  await panel.getByRole('button', { name: 'Speichern' }).click();
  // R1: Bestätigt → Dialog zu, Meldung unten rechts.
  await expect(panel).toHaveCount(0);
  await expect(page.locator('.meldungen .meldung--gut')).toContainText('Vorschau');

  await zeile(page, 'Elektro Beispiel GmbH').click();
  // „Kategorie ändern“ gibt es genau einmal (an der Kategorie, ohne Pfeil – es ist kein Sprung).
  await expect(panel.getByRole('button', { name: /Kategorie ändern/ })).toHaveCount(1);
  await expect(panel.getByRole('button', { name: 'Kategorie ändern' })).toHaveText('Ändern');
  await expect(panel.getByRole('button', { name: /^Ändern →/ })).toHaveCount(0);
  await panel.getByRole('button', { name: 'Aufteilen' }).click();
  await expect(panel.getByLabel('Teil 1 · Betrag')).toBeVisible();
  await panel.getByText('Prozent', { exact: true }).click();
  await expect(panel.getByLabel('Teil 1 · Prozent')).toBeVisible();
  await panel.getByRole('button', { name: 'Abbrechen' }).click();

  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);
  await expect(zeile(page, 'Elektro Beispiel GmbH')).toBeFocused();
});

test('Buchungen: Umbuchung zeigt ihr Gegenstück, Vorschlag lässt sich übernehmen', async ({ page }) => {
  await buchungen(page);
  await zeile(page, 'Umbuchung an Tagesgeld').click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('Gegenstück: Tagesgeld · 27.11.2026 · +300,00 €');
  await expect(panel.getByRole('button', { name: 'Lösen' })).toBeVisible();
  await page.keyboard.press('Escape');

  await zeile(page, 'Bäckerei Krume').click();
  await expect(panel).toContainText('Vorschlag aus früheren Buchungen');
  await expect(panel.getByRole('button', { name: 'Übernehmen' })).toBeVisible();
});

test('Buchungen: Einnahmen und Ausgaben zeigen ihren Rechenweg', async ({ page }) => {
  await buchungen(page);
  const knopf = page.locator('.bu-fuss [data-kennzahl^="einnahmen:"]');
  const text = (await knopf.textContent()) ?? '';
  await knopf.click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.locator('.rechenweg li')).not.toHaveCount(0);
  await expect(panel.locator('.rechenweg__ergebnis [data-kennzahl]')).toHaveText(text);
});

test('gleiche Zahl = gleicher Wert (Buchungen: Summen, Filter, Rechenweg)', async ({ page }) => {
  const alle: Record<string, Set<string>> = {};
  const merken = async () => {
    for (const [name, texte] of Object.entries(await kennzahlen(page))) {
      const menge = (alle[name] ??= new Set());
      texte.forEach((t) => menge.add(t));
    }
  };
  await buchungen(page);
  await kategorienOeffnen(page);
  await merken();
  const summen = page.locator('.bu-summen__zeile');
  const anzahl = await summen.count();
  expect(anzahl).toBeGreaterThan(5);
  for (let i = 0; i < anzahl; i++) {
    await summen.nth(i).click();
    await expect(summen.nth(i)).toHaveAttribute('aria-pressed', 'true');
    await merken();
    await page.locator('.bu-fuss [data-kennzahl^="ausgaben:"]').click();
    await page.locator('[data-seitenpanel]').waitFor();
    await merken();
    await page.keyboard.press('Escape');
    await page.locator('.bu-summen__zeile').first().waitFor();
  }
  for (const [name, texte] of Object.entries(alle)) {
    expect([...texte], `Kennzahl „${name}“ hat überall denselben Text`).toHaveLength(1);
  }
  expect(Object.keys(alle).some((n) => n.startsWith('kategorie:'))).toBe(true);
});

test('Buchungen: bei 900 px kein seitliches Überlaufen, Panel unter der Liste', async ({ page }) => {
  await buchungen(page, 900);
  await zeile(page, 'Elektro Beispiel GmbH').click();
  await page.locator('[data-seitenpanel]').waitFor();
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt).toBeLessThanOrEqual(masse.fenster);
});

test('Kategorien und Regeln: Kategorie und Regel im Seitenpanel, Löschen fragt mittig nach', async ({ page }) => {
  await kategorienUndRegeln(page);
  await expect(page.locator('[data-kategorie-zeile]').filter({ hasText: 'Wohnen' })).toContainText('Miete');
  await page.locator('[data-kategorie-zeile]').filter({ hasText: 'Wohnen' }).first().click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByRole('textbox', { name: 'Name', exact: true })).toHaveValue('Wohnen');
  await expect(panel.getByLabel('Name von Reparatur')).toBeVisible();
  await page.keyboard.press('Escape');

  const regel = page.locator('[data-regel-zeile]').filter({ hasText: 'Elektro Beispiel' });
  await expect(regel).toContainText('1 Treffer');
  await regel.click();
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Regel ändern');
  await panel.getByRole('button', { name: 'Löschen' }).click();
  const frage = page.getByRole('dialog', { name: 'Regel löschen?' });
  await expect(frage).toContainText('Regel löschen?');
  await frage.getByRole('button', { name: 'Abbrechen' }).click();
  await expect(frage).toHaveCount(0);
  await expect(panel).toBeVisible();

  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: '+ Regel anlegen' }).click();
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Neue Regel');
});

test('Buchungen und Kategorien: keine Textlinks, nichts unterstrichen, höchstens ein roter Knopf', async ({ page }) => {
  const pruefen = async (was: string) => {
    const unterstrichen = await page.evaluate(() =>
      [...document.querySelectorAll<HTMLElement>('body *')]
        .filter((element) => element.getClientRects().length > 0)
        .filter((element) => getComputedStyle(element).textDecorationLine.includes('underline'))
        .map((element) => element.outerHTML.slice(0, 80)),
    );
    expect(unterstrichen, `${was}: nichts Unterstrichenes`).toEqual([]);
    expect(await page.locator('a').count(), `${was}: keine Textlinks`).toBe(0);
    expect(await page.locator('.knopf--haupt:visible').count(), `${was}: höchstens ein Hauptknopf`).toBeLessThanOrEqual(
      1,
    );
  };
  await buchungen(page);
  await pruefen('Buchungen');
  await zeile(page, 'Elektro Beispiel GmbH').click();
  await pruefen('Buchungen mit Panel');
  await kategorienUndRegeln(page);
  await pruefen('Kategorien und Regeln');
  await page.locator('[data-kategorie-zeile]').first().click();
  await pruefen('Kategorie im Panel');
});

// Automatische Zuordnungen finden, prüfen, bestätigen oder ändern.

test('Buchungen: Zuordnungen der KI und des Händlerwissens tragen ein Zeichen an der Kategorie', async ({ page }) => {
  await buchungen(page);
  const ki = page.locator('[data-buchung-zeile]').filter({ has: page.locator('[data-herkunft="ki"]') });
  const haendler = page.locator('[data-buchung-zeile]').filter({ has: page.locator('[data-herkunft="haendler"]') });
  // Zeichen stehen an den Zeilen der gezeigten Seite; seit Schritt 9 · G (mehr Novemberbuchungen)
  // steht eine Zuordnung des Händlerwissens vom Monatsanfang auf Seite 2.
  await expect(ki).toHaveCount(3);
  await expect(haendler).toHaveCount(2);
  await expect(ki.filter({ hasText: 'Kinderkleidung Beispiel' })).toHaveCount(1);
  await expect(haendler.filter({ hasText: 'Familienkasse' })).toHaveCount(1);
  // Zeichen kurz, ausgeschrieben für Vorleseprogramme und als Hinweis.
  const zeichen = ki.first().locator('[data-herkunft]');
  await expect(zeichen).toHaveAttribute('title', 'von der KI zugeordnet');
  await expect(zeichen.locator('[aria-hidden="true"]')).toHaveText('KI');
  await expect(zeichen.locator('.nur-vorlesen')).toHaveText('von der KI zugeordnet');
  // Regel und Import bekommen kein Zeichen.
  await expect(zeile(page, 'Elektro Beispiel GmbH').locator('[data-herkunft]')).toHaveCount(0);
});

test('Buchungen: KI-Zuordnung finden (Filter „Herkunft“) und ändern – künftig immer so', async ({ page }) => {
  await buchungen(page);
  const summeVorher = await page.locator('.bu-fuss [data-kennzahl^="ausgaben"]').textContent();
  await page.getByRole('button', { name: /^Filter/ }).click();
  const herkunft = page.locator('[data-filter-herkunft]');
  await expect(herkunft.locator('option')).toHaveText([
    'Alle',
    'von der KI',
    'Händlerwissen',
    'Regel',
    'von Hand',
    'übernommen (Import)',
    'Vorschlag, unbestätigt',
    'ohne Kategorie',
  ]);
  await herkunft.selectOption({ label: 'von der KI' });
  await expect(page.locator('[data-herkunft-hinweis]')).toContainText(
    '3 Buchungen von der KI zugeordnet im November 2026',
  );
  await expect(page.locator('[data-buchung-zeile]')).toHaveCount(3);
  await expect(page.locator('[data-buchung-zeile] [data-herkunft="ki"]')).toHaveCount(3);
  // Die Summe gilt jetzt nur für diese Buchungen (eigener Kennzahl-Name).
  await expect(page.locator('.bu-fuss [data-kennzahl^="ausgaben"]')).toHaveAttribute('data-kennzahl', /\|herkunft=ki$/);
  await expect(page.locator('.bu-fuss [data-kennzahl^="ausgaben"]')).not.toHaveText(summeVorher ?? '');
  // „Filter ▾“ zählt den Herkunftsfilter mit.
  await expect(page.locator('.bu-filter__zahl')).toHaveText('1');

  await zeile(page, 'Kinderkleidung Beispiel').click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.locator('[data-von-der-ki]')).toHaveText('von der KI');
  await expect(panel).toContainText('von der KI zugeordnet');
  await expect(panel.locator('[data-zuordnung-bestaetigen]')).toHaveText('Stimmt so');
  await panel.getByRole('button', { name: 'Kategorie ändern' }).click();
  const auswahl = panel.getByRole('combobox', { name: /^Kategorie/ });
  await auswahl.selectOption({ label: 'Persönliches › Kleidung' });
  await panel.getByText('Künftig immer so für „Kinderkleidung Beispiel“').click();
  await panel.getByRole('button', { name: 'Speichern' }).click();
  await expect(panel).toHaveCount(0);
  await expect(page.locator('.meldungen .meldung--gut')).toContainText('Vorschau');

  // „Stimmt so“ bestätigt eine Zuordnung mit einem Klick; der Dialog schließt.
  await zeile(page, 'Onlineshop').click();
  await panel.locator('[data-zuordnung-bestaetigen]').click();
  await expect(panel).toHaveCount(0);

  // Händlerwissen: eigener Eintrag im Filter, „Händlerwissen“ im Dialog.
  await herkunft.selectOption({ label: 'Händlerwissen' });
  await expect(page.locator('[data-herkunft-hinweis]')).toContainText('vom Händlerwissen zugeordnet');
  await zeile(page, 'Familienkasse').click();
  await expect(panel.locator('[data-herkunft-marke="haendler"]')).toHaveText('Händlerwissen');
  await expect(panel).toContainText('eingebautes Händlerwissen');
  await expect(panel.locator('[data-zuordnung-bestaetigen]')).toHaveText('Stimmt so');
  await page.keyboard.press('Escape');

  // Zurücksetzen zeigt wieder alle.
  await page.getByRole('button', { name: 'Filter zurücksetzen' }).click();
  await expect(page.locator('[data-herkunft-hinweis]')).toHaveCount(0);
  await expect(page.locator('.bu-fuss [data-kennzahl^="ausgaben"]')).toHaveText(summeVorher ?? '');
});

test('Buchungen: Adresse mit Herkunft öffnet die gefilterte Liste', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await oeffne(page, 'zustand=offen&seite=geld&reiter=buchungen&herkunft=ki');
  await page.locator('[data-buchung-zeile]').first().waitFor();
  await expect(page.locator('[data-filter-herkunft]')).toHaveValue('ki');
  await expect(page.locator('[data-buchung-zeile]')).toHaveCount(3);
});

test.describe('Bildvergleich Herkunft', () => {
  test('buchungen-herkunft-ki', async ({ page }) => {
    await buchungen(page);
    await page.getByRole('button', { name: /^Filter/ }).click();
    await page.locator('[data-filter-herkunft]').selectOption('ki');
    await page.locator('[data-herkunft-hinweis]').waitFor();
    await page.mouse.move(700, 890);
    await expect(page).toHaveScreenshot('buchungen-herkunft-ki.png');
  });

  test('buchungen-herkunft-dialog-dunkel-schmal', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await buchungen(page, 900);
    await zeile(page, 'Kinderkleidung Beispiel').click();
    await page.locator('[data-seitenpanel] [data-zuordnung-bestaetigen]').waitFor();
    await page.mouse.move(450, 5);
    await expect(page).toHaveScreenshot('buchungen-herkunft-dialog-dunkel-schmal.png');
    const masse = await page.evaluate(() => ({
      inhalt: document.documentElement.scrollWidth,
      fenster: document.documentElement.clientWidth,
    }));
    expect(masse.inhalt).toBeLessThanOrEqual(masse.fenster);
  });
});
