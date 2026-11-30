import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffneSeite } from './hilfen';

// AP5 · Plan (Monatsblatt) und Geld › Vorschau. Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json).

async function oeffnePlan(page: Page) {
  await oeffneSeite(page, 'plan');
  await page.locator('table.blatt').waitFor();
}

async function oeffneVorschau(page: Page) {
  await oeffneSeite(page, 'geld&reiter=vorschau');
  await page.locator('.diagramm svg').waitFor();
}

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

test.describe('Bildvergleich Plan und Vorschau', () => {
  test('monatsblatt', async ({ page }) => {
    await oeffnePlan(page);
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('monatsblatt.png', { fullPage: true });
  });

  test('vorschau', async ({ page }) => {
    await oeffneVorschau(page);
    await page.mouse.move(250, 5);
    await expect(page).toHaveScreenshot('vorschau.png', { fullPage: true });
  });

  test('start-mit-frei', async ({ page }) => {
    await oeffneSeite(page, 'start');
    await page.getByRole('button', { name: 'Wie gerechnet?' }).nth(1).click();
    await page.locator('[data-seitenpanel]').waitFor();
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('start-mit-frei.png');
  });

  test('vorschau-dunkel-konto', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await oeffneVorschau(page);
    await page.getByLabel('Konto', { exact: true }).selectOption({ label: 'Girokonto Tom' });
    await page.mouse.move(250, 5);
    await expect(page).toHaveScreenshot('vorschau-dunkel-konto.png');
  });
});

test('gleiche Zahl = gleicher Wert: Kontostand heute in Vorschau, Start und Konten', async ({ page }) => {
  const alle: Record<string, Set<string>> = {};
  const merken = (gefunden: Record<string, string[]>) => {
    for (const [name, texte] of Object.entries(gefunden)) {
      const menge = (alle[name] ??= new Set());
      texte.forEach((text) => menge.add(text));
    }
  };
  await oeffneSeite(page, 'start');
  const start = await kennzahlen(page);
  merken(start);
  await oeffneSeite(page, 'konten');
  const konten = await kennzahlen(page);
  merken(konten);

  await oeffneVorschau(page);
  const vorschau = await kennzahlen(page);
  merken(vorschau);
  // Jeder Bereich (Summe und jedes Konto) einmal ansehen.
  const auswahl = page.getByLabel('Konto', { exact: true });
  const werte = await auswahl.locator('option').evaluateAll((liste) => liste.map((o) => (o as HTMLOptionElement).value));
  expect(werte.length).toBeGreaterThan(2);
  for (const wert of werte) {
    await auswahl.selectOption(wert);
    merken(await kennzahlen(page));
  }

  // Die Kontostände der Vorschau sind dieselben Kennzahlen wie in Konten – mit demselben Text.
  const kontostaende = Object.keys(konten).filter((name) => name.startsWith('kontostand:'));
  expect(kontostaende.length).toBeGreaterThan(0);
  for (const name of kontostaende) {
    expect(vorschau[name]?.[0], `${name} steht in der Vorschau`).toBe(konten[name]?.[0]);
    expect(start[name]?.[0], `${name} steht auf dem Start`).toBe(konten[name]?.[0]);
  }
  // „Frei bis zum nächsten Eingang“ auf dem Start = in der Vorschau.
  expect(start['frei_bis_eingang']?.[0]).toBeTruthy();
  expect(vorschau['frei_bis_eingang']?.[0]).toBe(start['frei_bis_eingang']?.[0]);
  for (const [name, texte] of Object.entries(alle)) {
    expect([...texte], `Kennzahl „${name}“ hat überall denselben Text`).toHaveLength(1);
  }
});

test('Monatsblatt: gleiche Kennzahl in Tabelle und Seitenpanel, Monat vor und zurück', async ({ page }) => {
  await oeffnePlan(page);
  await expect(page.getByRole('heading', { level: 2, name: 'November 2026' })).toBeVisible();
  const tabelle = await kennzahlen(page);
  await page.getByRole('button', { name: /^Ist Miete/ }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByText('Hausverwaltung Beispiel')).toBeVisible();
  const imPanel = await kennzahlen(page);
  for (const [name, texte] of Object.entries(imPanel)) {
    expect(new Set(texte).size, `Kennzahl „${name}“`).toBe(1);
    if (tabelle[name]) expect(texte[0]).toBe(tabelle[name]?.[0]);
  }
  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);
  await expect(page.getByRole('button', { name: /^Ist Miete/ })).toBeFocused();

  await page.getByRole('button', { name: 'Monat vor' }).click();
  await expect(page.getByRole('heading', { level: 2, name: 'Dezember 2026' })).toBeVisible();
  await expect(page.getByText('Kfz-Versicherung (jährlich)')).toBeVisible();
  await page.getByRole('button', { name: 'Laufender Monat' }).click();
  await expect(page.getByRole('heading', { level: 2, name: 'November 2026' })).toBeVisible();
  await page.getByRole('button', { name: 'Monat zurück' }).click();
  await expect(page.getByRole('heading', { level: 2, name: 'Oktober 2026' })).toBeVisible();
});

test('Monatsblatt: Planbetrag wird erst beim Anklicken zum Eingabefeld und fragt nach der Reichweite', async ({
  page,
}) => {
  await oeffnePlan(page);
  // Ruhige Ansicht: zunächst kein Eingabefeld in der Tabelle.
  await expect(page.locator('table.blatt input')).toHaveCount(0);
  await page.getByRole('button', { name: /^Planbetrag Miete ändern/ }).click();
  const feld = page.getByLabel('Planbetrag Miete in Euro');
  await expect(feld).toBeFocused();
  await expect(feld).toHaveValue('1.240,00');
  expect(await feld.evaluate((e) => getComputedStyle(e).backgroundColor)).toBe('rgb(255, 255, 255)');
  // Esc verwirft.
  await page.keyboard.press('Escape');
  await expect(page.locator('table.blatt input')).toHaveCount(0);
  // Ungültige Eingabe: verständlicher Fehler, Feld bleibt.
  await page.getByRole('button', { name: /^Planbetrag Miete ändern/ }).click();
  await feld.fill('viel');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('alert')).toContainText('kein gültiger Betrag');
  // Gültige Eingabe: Rückfrage „nur dieser Monat“ oder „ab jetzt immer“.
  await feld.fill('1.300');
  await page.keyboard.press('Enter');
  const frage = page.getByRole('group', { name: 'Planbetrag ändern' });
  await expect(frage).toContainText('Miete');
  await expect(frage.getByRole('button', { name: 'Nur im November' })).toBeFocused();
  await expect(frage.getByRole('button', { name: 'Ab November dauerhaft' })).toBeVisible();
  await page.mouse.move(700, 895);
  await expect(page).toHaveScreenshot('monatsblatt-frage.png');
  await frage.getByRole('button', { name: 'Abbrechen' }).click();
  await expect(frage).toHaveCount(0);
});

test('Monatsblatt: Planposten im Seitenpanel ansehen und neu anlegen', async ({ page }) => {
  await oeffnePlan(page);
  await page.getByRole('button', { name: 'Haushaltsgeld Lena', exact: true }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByLabel('Name', { exact: true })).toHaveValue('Haushaltsgeld Lena');
  await expect(panel.getByLabel('Von Konto')).toBeVisible();
  await expect(panel.getByText('ab 01.12.2026: 1.000,00 €')).toBeVisible();
  await expect(panel.getByRole('button', { name: 'Entfällt in diesem Monat' })).toBeVisible();
  // Die Liste bleibt sichtbar, höchstens ein roter Hauptknopf.
  await expect(page.locator('table.blatt')).toBeVisible();
  expect(await page.locator('.knopf--haupt:visible').count()).toBe(1);
  await page.mouse.move(400, 895);
  await expect(page).toHaveScreenshot('monatsblatt-panel.png');
  await page.keyboard.press('Escape');

  await page.getByRole('button', { name: '+ Planposten' }).click();
  await expect(panel.getByRole('heading', { name: 'Neuer Planposten' })).toBeVisible();
  await expect(panel.getByLabel('Gilt ab (Datum)')).toHaveValue('01.11.2026');
  await panel.getByLabel('Art', { exact: true }).selectOption({ label: 'Budget für wechselnde Ausgaben' });
  await expect(panel.getByLabel('Betrag je Monat in €')).toBeVisible();
  await expect(panel.getByLabel('Wie oft')).toHaveCount(0);
  await panel.getByLabel('Art', { exact: true }).selectOption({ label: 'Einnahme' });
  await panel.getByLabel('Das ist ein Gehalt').check();
  await expect(panel.getByLabel('Gehalt von')).toBeVisible();
});

test('Vorschau: Engpass mit Vorschlag, Umschalter Konto und Zeitraum, Tabelle als Alternative', async ({ page }) => {
  await oeffneVorschau(page);
  const engpass = page.locator('[data-engpass]');
  await expect(engpass).toContainText('Girokonto Tom fällt am 02.12. auf −146,80 €');
  await expect(engpass).toContainText('200,00 € von „Tagesgeld“ auf „Girokonto Tom“ umbuchen');
  await expect(engpass).toContainText('spätestens Dienstag, 01.12.2026');
  await expect(engpass.getByRole('button', { name: 'Umbuchung vormerken' })).toBeVisible();
  // Rot ist „Achtung“, kein zweiter Hauptknopf.
  expect(await page.locator('.knopf--haupt:visible').count()).toBe(0);

  // Herkunft jedes Werts in „Nächste Termine“.
  const termine = page.getByRole('region', { name: 'Nächste Termine' });
  await expect(termine.getByRole('row', { name: /Gehalt Lena/ })).toContainText('erwartet · mit Sicherheit 90 %');
  await expect(termine.getByRole('row', { name: /Miete/ })).toContainText('geplant');
  await expect(termine.getByRole('row', { name: /^01\.12\.–31\.12\. Lebensmittel Gem/ })).toContainText('geschätzt (Budget)');

  // Konto wählen (über die Zeile „Je Konto“).
  await page.getByRole('button', { name: 'Girokonto Tom →' }).click();
  await expect(page.getByLabel('Konto', { exact: true })).toHaveValue(/^konto:/);
  await expect(page.getByRole('heading', { name: 'Girokonto Tom, nächste 90 Tage' })).toBeVisible();
  await expect(page.locator('.diagramm svg')).toContainText('Engpass 02.12.');

  // Diagramm mit der Tastatur ablesen.
  await page.locator('.diagramm svg').focus();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('.diagramm__tipp')).toContainText('02.12.2026');
  await expect(page.locator('.diagramm__tipp')).toContainText('−146,80 €');

  // Tabelle als Alternative zum Diagramm.
  await page.getByRole('button', { name: 'Als Tabelle zeigen' }).click();
  await expect(page.getByRole('row', { name: /^02\.12\.2026/ })).toContainText('−146,80 €');

  // 12 Monate
  await page.getByRole('button', { name: '12 Monate' }).click();
  const monate = page.getByRole('region', { name: 'Stände am Monatsende für 12 Monate' });
  await expect(monate.getByRole('row')).toHaveCount(13);
  await expect(monate.getByRole('row', { name: /Oktober 2027/ })).toBeVisible();
});

test('Plan und Vorschau laufen bei 900 px nicht seitlich über, auch mit Panel', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 800 });
  await oeffnePlan(page);
  await ohneUeberlauf(page, 'plan');
  await page.getByRole('button', { name: 'Miete', exact: true }).click();
  await page.locator('[data-seitenpanel]').waitFor();
  await ohneUeberlauf(page, 'plan mit Panel');
  await oeffneVorschau(page);
  await ohneUeberlauf(page, 'vorschau');
  await page.getByRole('button', { name: '12 Monate' }).click();
  await ohneUeberlauf(page, 'vorschau 12 Monate');
});

test('nur zum Ansehen: Ändern wird mit klarem Text abgelehnt', async ({ page }) => {
  await page.goto('/?zustand=offen&nurlesen=1&seite=plan');
  await page.locator('table.blatt').waitFor();
  await page.getByRole('button', { name: /^Planbetrag Miete ändern/ }).click();
  await page.getByLabel('Planbetrag Miete in Euro').fill('1.300');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('alert')).toContainText('nur zum Ansehen');
});
