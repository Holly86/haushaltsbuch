import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffne, oeffneSeite, unterseite } from './hilfen';

// U4 · Kleinigkeiten (docs/PLAN-SCHRITT-5.md): drei Einstellungen an ihrem eigenen Ort änderbar,
// „Notwendige Budgets“ als Kästchen mit Kategorienamen, „Wirkung messen“ bei einer Sondertilgung.
// Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json). Ändern wird nur nachgespielt.

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

function amOrt(page: Page, schluessel: string) {
  return page.locator(`[data-einstellung-am-ort="${schluessel}"]`);
}

async function oeffneSicherung(page: Page) {
  await oeffneSeite(page, 'sicherung');
  await amOrt(page, 'sicherung.automatisch').waitFor();
}

async function oeffneAnbindung(page: Page) {
  await oeffneSeite(page, 'ki&reiter=anbindung-und-kosten');
  await amOrt(page, 'ki.zeitlimit_sekunden').waitFor();
}

async function oeffneBudgets(page: Page) {
  await oeffne(page, 'zustand=offen&seite=einstellungen&reiter=berechnung');
  await page.locator('[data-einstellung="plan.notwendige_budgets"]').click();
  await page.locator('[data-seitenpanel]').waitFor();
}

async function oeffneMassnahmen(page: Page) {
  await oeffneSeite(page, 'vertraege');
  await page.locator('[data-vertragsliste]').waitFor();
  // Im schmalen Fenster liegt die Seitenleiste hinter ☰.
  if (!(await page.getByRole('navigation', { name: 'Bereiche' }).isVisible())) {
    await page.getByRole('button', { name: 'Menü ausklappen' }).click();
  }
  await unterseite(page, 'Maßnahmen').click();
  await page.locator('[data-wirkung]').waitFor();
}

/** Hält die vorbereitete Sondertilgung (2.000,00 € Autokredit, 01.11.2026) fest. */
async function sondertilgungFesthalten(page: Page) {
  await page.getByRole('button', { name: 'Umgesetzte Maßnahme festhalten' }).click();
  const panel = page.locator('[data-seitenpanel]');
  await panel.getByLabel('Art der Maßnahme').selectOption('sondertilgung');
  await panel.getByLabel('Was wurde umgesetzt').fill('Sondertilgung Autokredit');
  await panel.getByLabel('Kredit', { exact: true }).selectOption({ label: 'Autokredit' });
  await panel.getByLabel('Umgesetzt am').fill('01.11.2026');
  await panel.getByLabel('Sondertilgung in €').fill('2.000,00');
  await panel.getByRole('button', { name: 'Speichern' }).click();
  await page.locator('[data-tilgung-laufzeit]').waitFor();
}

test.describe('Bildvergleich Kleinigkeiten', () => {
  test('sicherung-automatisch-panel', async ({ page }) => {
    await oeffneSicherung(page);
    await amOrt(page, 'sicherung.automatisch').getByRole('button', { name: /^Ändern/ }).click();
    await page.locator('[data-seitenpanel]').waitFor();
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('sicherung-automatisch-panel.png');
  });

  test('einstellungen-budgets-panel', async ({ page }) => {
    await oeffneBudgets(page);
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('einstellungen-budgets-panel.png');
  });

  test('vertraege-massnahmen-tilgung', async ({ page }) => {
    await oeffneMassnahmen(page);
    await sondertilgungFesthalten(page);
    await page.keyboard.press('Escape');
    await page.locator('[data-wirkung]').scrollIntoViewIfNeeded();
    await page.mouse.move(700, 5);
    await expect(page.locator('[data-wirkung]')).toHaveScreenshot('vertraege-massnahmen-tilgung.png');
  });
});

test('Sicherung: „Automatisch“ an ihrem Ort ändern und zurücksetzen', async ({ page }) => {
  await oeffneSicherung(page);
  const zeile = amOrt(page, 'sicherung.automatisch');
  await expect(zeile).toContainText('täglich, beim ersten Öffnen nach 03:00');
  await zeile.getByRole('button', { name: 'Ändern Automatisch' }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('Täglich, beim ersten Öffnen nach 03:00.');
  await panel.getByRole('radio', { name: 'aus' }).check();
  await panel.getByRole('button', { name: 'Speichern' }).click();
  await expect(panel.locator('[data-meldung="gut"]')).toHaveText('Gespeichert: Automatisch sichern – aus.');
  await expect(zeile.locator('[data-am-ort-wert]')).toHaveText('aus');
  await expect(zeile).toContainText('geändert');
  await panel.getByRole('button', { name: /^Standard wiederherstellen/ }).click();
  await expect(zeile.locator('[data-am-ort-wert]')).toHaveText('täglich, beim ersten Öffnen nach 03:00');
  // Esc schließt, der Fokus geht zurück auf „Ändern“.
  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);
  await expect(zeile.getByRole('button', { name: 'Ändern Automatisch' })).toBeFocused();
});

test('KI: „Höchstens warten“ an ihrem Ort, mit der Prüfung der KI (5 bis 600 Sekunden)', async ({ page }) => {
  await oeffneAnbindung(page);
  const zeile = amOrt(page, 'ki.zeitlimit_sekunden');
  await expect(zeile).toContainText('Höchstens warten auf eine Antwort');
  await expect(zeile.locator('[data-am-ort-wert]')).toHaveText('60 Sekunden');
  await zeile.getByRole('button', { name: /^Ändern/ }).click();
  const panel = page.locator('[data-seitenpanel]');
  const feld = panel.getByLabel('KI: höchstens warten');
  await feld.fill('3');
  await panel.getByRole('button', { name: 'Speichern' }).click();
  await expect(panel.locator('[data-meldung="fehler"]')).toContainText('5 bis 600');
  await feld.fill('90');
  await panel.getByRole('button', { name: 'Speichern' }).click();
  await expect(panel.locator('[data-meldung="gut"]')).toHaveText('Gespeichert: KI: höchstens warten – 90 Sekunden.');
  await expect(zeile.locator('[data-am-ort-wert]')).toHaveText('90 Sekunden');
});

test('PSD2: „An die Erneuerung erinnern“ klappt im Konto-Panel auf', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=einstellungen&reiter=konten-und-banken');
  await page.locator('[data-konto-verwaltung]').filter({ hasText: 'Tagesgeld' }).first().click();
  const psd2 = page.locator('[data-psd2]');
  await psd2.getByLabel('Umsätze für dieses Konto über einen PSD2-Dienst abrufen').click();
  await expect(psd2).toHaveAttribute('data-psd2', 'dienst_fehlt');
  const zeile = amOrt(page, 'psd2.erinnern_tage_vorher');
  await expect(zeile.locator('[data-am-ort-wert]')).toHaveText('14 Tage');
  await zeile.getByRole('button', { name: /^Ändern/ }).click();
  // Kein zweites Seitenpanel: Die Eingabe klappt darunter auf.
  await expect(page.locator('[data-seitenpanel]')).toHaveCount(1);
  await zeile.getByRole('textbox', { name: /^PSD2: erinnern vor Ablauf/ }).fill('61');
  await zeile.getByRole('button', { name: 'Speichern' }).click();
  await expect(zeile.locator('[data-meldung="fehler"]')).toContainText('0 bis 60');
  await zeile.getByRole('textbox', { name: /^PSD2: erinnern vor Ablauf/ }).fill('21 Tage');
  await zeile.getByRole('button', { name: 'Speichern' }).click();
  await expect(zeile.locator('[data-am-ort-wert]')).toHaveText('21 Tage');
  await zeile.getByRole('button', { name: /^Zuklappen/ }).click();
  await expect(zeile.getByRole('button', { name: 'Speichern' })).toHaveCount(0);
  await ohneUeberlauf(page, 'PSD2 im Konto-Panel');
});

test('Notwendige Budgets: Kategorienamen, Kästchen, gespeichert als Kennungen', async ({ page }) => {
  await oeffneBudgets(page);
  const zeile = page.locator('[data-einstellung="plan.notwendige_budgets"]');
  await expect(zeile).toContainText('Lebensmittel, Wohnen, Energie, Mobilität, Gesundheit, Kinder');
  const panel = page.locator('[data-seitenpanel]');
  const kaestchen = panel.getByRole('group', { name: 'Notwendige Budgets' });
  await expect(kaestchen.getByRole('checkbox', { name: 'Wohnen' })).toBeChecked();
  await expect(kaestchen.getByRole('checkbox', { name: 'Freizeit' })).not.toBeChecked();
  await kaestchen.getByRole('checkbox', { name: 'Kinder' }).uncheck();
  await panel.getByRole('button', { name: 'Speichern' }).click();
  await expect(panel.locator('[data-meldung="gut"]')).toHaveText(
    // Reihenfolge der Kategorien wie in Kategorien und Regeln.
    'Gespeichert: Notwendige Budgets – Wohnen, Energie, Lebensmittel, Mobilität, Gesundheit.',
  );
  await expect(zeile).toContainText('geändert');
  await expect(kaestchen.getByRole('checkbox', { name: 'Kinder' })).not.toBeChecked();
  await panel.getByRole('button', { name: /^Standard wiederherstellen/ }).click();
  await expect(kaestchen.getByRole('checkbox', { name: 'Kinder' })).toBeChecked();
  await ohneUeberlauf(page, 'Budgets');
});

test('Wirkung messen: Sondertilgung mit kürzerer Laufzeit und wegfallenden Raten', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 1000 });
  await oeffneMassnahmen(page);
  // Formular: Bei einer Kreditmaßnahme gibt es keine Zahlung „vorher/geplant“, dafür den Betrag.
  await page.getByRole('button', { name: 'Umgesetzte Maßnahme festhalten' }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByLabel('Zahlung vorher in €')).toBeVisible();
  await panel.getByLabel('Art der Maßnahme').selectOption('umschulden');
  await expect(panel.getByLabel('Zahlung vorher in €')).toHaveCount(0);
  await expect(panel.getByLabel('Neuer Sollzins in %')).toBeVisible();
  await expect(panel.getByLabel('Neuer Kredit')).toBeVisible();
  // Andere Angaben rechnet nur das Programm – ehrlich gesagt.
  await panel.getByLabel('Was wurde umgesetzt').fill('Umgeschuldet');
  await panel.getByLabel('Kredit', { exact: true }).selectOption({ label: 'Autokredit' });
  await panel.getByLabel('Neuer Sollzins in %').fill('3,00');
  await panel.getByRole('button', { name: 'Speichern' }).click();
  await expect(panel.locator('[data-meldung="fehler"]')).toContainText('Gerechnet wird nur im Programm');
  await page.keyboard.press('Escape');

  await sondertilgungFesthalten(page);
  const wirkung = page.locator('[data-wirkung]');
  await expect(wirkung.locator('[data-tilgung-laufzeit]')).toContainText(
    'Letzte Rate am 01.05.2028 statt am 01.12.2028: 7 Monate kürzer',
  );
  await expect(wirkung).toContainText('Geplant – gemessen wird ab dem 01.05.2028');
  await expect(wirkung).toContainText('gesamt');
  await page.keyboard.press('Escape');
  // Wegfallende Raten mit Rechenweg vorher/nachher.
  await wirkung.locator('[data-tilgung-laufzeit]').getByRole('button').click();
  const rechenweg = page.locator('[data-seitenpanel]');
  await expect(rechenweg).toContainText('25 Raten nach dem 01.11.2026 wie vereinbart');
  await expect(rechenweg).toContainText('18 Raten mit der Sondertilgung');
  await ohneUeberlauf(page, 'Wirkung einer Sondertilgung');
  const alle = await kennzahlen(page);
  for (const [name, texte] of Object.entries(alle)) {
    expect([...new Set(texte)], `Kennzahl ${name}`).toHaveLength(1);
  }
});

test('Dunkel und schmal: Sicherung und KI ohne seitliches Überlaufen, mit offenem Panel', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.setViewportSize({ width: 700, height: 900 });
  await oeffneSicherung(page);
  await amOrt(page, 'sicherung.automatisch').getByRole('button', { name: /^Ändern/ }).click();
  await page.locator('[data-seitenpanel]').waitFor();
  await ohneUeberlauf(page, 'Sicherung schmal');
  await oeffneAnbindung(page);
  await ohneUeberlauf(page, 'KI schmal');
});
