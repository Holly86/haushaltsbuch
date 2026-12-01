import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffneSeite } from './hilfen';

// S5 · Besitz › Nebenkosten. Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json):
// Betriebskostenabrechnung 2025 der erfundenen „Musterwohnen GmbH“.

async function oeffneNebenkosten(page: Page, zusatz = '') {
  await oeffneSeite(page, `besitz&reiter=nebenkosten${zusatz}`);
  await page.locator('[data-nk-zeile]').first().waitFor();
}

/** Öffnet die Abrechnung im Dialog und klappt den Abschnitt „Posten“ auf. */
async function postenOeffnen(page: Page) {
  const knopf = page.locator('[data-seitenpanel]').getByRole('button', { name: /^Posten/ });
  await knopf.waitFor();
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
  await page.locator('[data-seitenpanel] [data-nk-posten]').first().waitFor();
}

/** Ein Posten im Seitenpanel nach seiner Bezeichnung. */
function posten(page: Page, name: string) {
  return page
    .locator('[data-seitenpanel] [data-nk-posten]')
    .filter({ has: page.locator('.nk-posten__name', { hasText: name }) });
}

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

test.describe('Bildvergleich Nebenkosten', () => {
  test('nebenkosten', async ({ page }) => {
    await oeffneNebenkosten(page);
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('nebenkosten.png', { fullPage: true });
  });

  test('nebenkosten-panel', async ({ page }) => {
    await oeffneNebenkosten(page, '&id=1');
    await page.locator('[data-seitenpanel] [data-nk-einwand]').waitFor();
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('nebenkosten-panel.png', { fullPage: true });
  });
});

test('Liste: ganze Zeile, Ergebnis und möglicher Einwand als Kennzahl, Frist als Pille', async ({ page }) => {
  await oeffneNebenkosten(page);
  const zeile = page.locator('[data-nk-zeile="1"]');
  await expect(zeile).toContainText('Nebenkosten 2025 · Musterwohnen GmbH');
  await expect(zeile).toContainText('01.01.2025 – 31.12.2025 · angekommen 20.10.2026');
  await expect(zeile.locator('[data-kennzahl="nebenkosten_ergebnis:1"]')).toHaveText('152,50 €');
  await expect(zeile.locator('[data-kennzahl="nebenkosten_einwand:1"]')).toHaveText('370,00 €');
  await expect(zeile.locator('.pille')).toHaveText('Einwand bis 20.10.2027');
  await zeile.click();
  await expect(page.locator('[data-seitenpanel]')).toBeVisible();
  await expect(zeile).toHaveAttribute('aria-expanded', 'true');
});

test('Seitenpanel: Posten mit Grund und Quelle, Fristen und Rechenweg; gleiche Zahl = gleicher Wert', async ({ page }) => {
  await oeffneNebenkosten(page, '&id=1');
  const panel = page.locator('[data-seitenpanel]');
  // Zugeklappt zeigt „Fristen“ die laufende Einwandfrist in der Kopfzeile.
  await expect(panel.getByRole('button', { name: /^Fristen/ })).toContainText('bis 20.10.2027 · noch 324 Tage');
  await postenOeffnen(page);
  await panel.getByRole('button', { name: /^Fristen/ }).click();

  const verwaltung = posten(page, 'Verwaltungskosten');
  await expect(verwaltung.locator('.pille').first()).toHaveText('nicht umlagefähig');
  await expect(verwaltung).toContainText('§ 1 Abs. 2 Nr. 1 BetrKV');
  const kabel = posten(page, 'Kabelanschluss (TV)');
  await expect(kabel.locator('.pille').first()).toHaveText('nicht umlagefähig');
  await expect(kabel).toContainText('01.07.2024');
  const garten = posten(page, 'Gartenpflege');
  await expect(garten).toContainText('auffällig hoch');
  await expect(garten).toContainText('3,20 € je m² und Jahr · Orientierung 1,80 €');
  // Unbekannte Kostenart: ehrlich als Lücke, Auswahl im Panel.
  await expect(panel.getByLabel('Kostenart für „Rauchwarnmelder“')).toBeVisible();
  await expect(panel.getByText('Vorläufig – es fehlen: 1 Kostenart.')).toBeVisible();

  await expect(panel.locator('[data-nk-frist="Abrechnungsfrist"] .pille')).toHaveText('eingehalten (bis 31.12.2026)');
  await expect(panel.locator('[data-nk-frist="Einwandfrist"] .pille')).toHaveText('bis 20.10.2027 · noch 324 Tage');

  // Der Wert einer Kennzahl öffnet ihren Rechenweg im Dialog.
  await panel.getByRole('button', { name: /^Möglicher Einwand: 370,00 €/ }).click();
  await expect(page.locator('.rechenweg').filter({ hasText: 'Verwaltungskosten: nicht umlagefähig' })).toBeVisible();

  const alle = await kennzahlen(page);
  for (const [name, werte] of Object.entries(alle)) {
    expect(new Set(werte).size, `${name}: überall derselbe Wert`).toBe(1);
  }
  expect(alle['nebenkosten_einwand:1']?.[0]).toBe('370,00 €');
  await page.keyboard.press('Escape');
  await expect(panel).toBeVisible();
});

test('Widerspruch: Entwurf mit Fakten, Fristhinweis, nichts wird versendet', async ({ page }) => {
  await oeffneNebenkosten(page, '&id=1');
  await page.getByRole('button', { name: 'Widerspruch entwerfen' }).click();
  const entwurf = page.locator('[data-schreiben]');
  await expect(entwurf).toBeVisible();
  const brief = entwurf.locator('textarea');
  await expect(brief).toHaveValue(/Musterwohnen GmbH/);
  await expect(brief).toHaveValue(/Verwaltungskosten/);
  await expect(brief).toHaveValue(/370,00 €/);
  await expect(brief).toHaveValue(/\[Ihr Name\]/);
  await expect(entwurf).toContainText('20.10.2027');
  await expect(entwurf).toContainText('verschickt nichts');
});

test('Ändern im Seitenpanel: Formular mit Posten, Prüfung im Kern', async ({ page }) => {
  await oeffneNebenkosten(page, '&id=1');
  await page.locator('[data-seitenpanel]').getByRole('button', { name: 'Ändern', exact: true }).click();
  const formular = page.getByRole('form', { name: 'Nebenkostenabrechnung' });
  await expect(formular.getByLabel('Abrechnung von')).toHaveValue('Musterwohnen GmbH');
  await expect(formular.getByLabel('Wohnfläche in m²')).toHaveValue('72,50');
  await formular.getByLabel('Abrechnung von').fill('');
  // Speichern steht in der Fußleiste des Dialogs.
  await page.locator('[data-seitenpanel]').getByRole('button', { name: 'Speichern' }).click();
  await expect(page.getByRole('alert')).toContainText('Bitte angeben, wer abrechnet');
  // Die Liste bleibt sichtbar.
  await expect(page.locator('[data-nk-zeile="1"]')).toBeVisible();
});

test('Neue Abrechnung und Vergleichswerte im Seitenpanel', async ({ page }) => {
  await oeffneNebenkosten(page);
  await page.getByRole('button', { name: '+ Abrechnung erfassen' }).click();
  await expect(page.getByRole('form', { name: 'Nebenkostenabrechnung' })).toBeVisible();
  await page.keyboard.press('Escape');
  await page.getByRole('region', { name: 'Vergleichswerte' }).getByRole('button', { name: 'Ändern' }).click();
  const formular = page.getByRole('form', { name: 'Vergleichswerte' });
  await expect(formular.getByLabel('Quelle')).toHaveValue(/Betriebskostenspiegel des Deutschen Mieterbunds/);
  await formular.getByLabel('Werte (Cent je m² und Monat)').fill('grundsteuer achtzehn');
  await page.locator('[data-seitenpanel]').getByRole('button', { name: 'Speichern' }).click();
  await expect(page.getByRole('alert')).toContainText('kennung=Cent');
});

test('Nur ansehen: nichts lässt sich ändern', async ({ page }) => {
  await oeffneSeite(page, 'besitz&reiter=nebenkosten&id=1&nurlesen=1');
  await postenOeffnen(page);
  await expect(page.getByRole('button', { name: '+ Abrechnung erfassen' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Widerspruch entwerfen' })).toHaveCount(0);
});

test('Dunkel und schmal: Liste und Panel ohne seitliches Überlaufen', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.setViewportSize({ width: 900, height: 900 });
  await oeffneNebenkosten(page);
  await ohneUeberlauf(page, 'Nebenkosten');
  await page.locator('[data-nk-zeile="1"]').click();
  await postenOeffnen(page);
  await ohneUeberlauf(page, 'Nebenkosten mit Panel');
  await expect(page).toHaveScreenshot('nebenkosten-dunkel-900px.png', { fullPage: true });
});
