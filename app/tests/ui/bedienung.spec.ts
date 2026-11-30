import { expect, test } from '@playwright/test';
import { oeffne, oeffneSeite } from './hilfen';

test('falsche Passphrase zeigt den Fehlertext, die richtige öffnet den Start', async ({ page }) => {
  await oeffne(page, 'zustand=gesperrt');
  const feld = page.getByLabel('Haushalts-Passphrase');
  await expect(feld).toHaveAttribute('type', 'password');

  await feld.fill('ganz-falsch');
  await page.getByRole('button', { name: 'Öffnen' }).click();
  await expect(page.getByRole('alert')).toHaveText('Die Passphrase stimmt nicht.');

  await feld.fill('beispielhaushalt');
  await page.getByRole('button', { name: 'Öffnen' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Start' })).toBeVisible();
  await expect(page.locator('[data-kennzahl="auf_allen_konten"]').first()).toBeVisible();
});

test('Beispielhaushalt ansehen öffnet mit Banner', async ({ page }) => {
  await oeffne(page, 'zustand=gesperrt');
  await page.getByRole('button', { name: 'Beispielhaushalt ansehen' }).click();
  await expect(page.getByText('Beispielhaushalt – erfundene Daten')).toBeVisible();
});

test('woanders geöffnet: „Nur ansehen“ öffnet zum Ansehen, Ändern ist aus', async ({ page }) => {
  await oeffne(page, 'zustand=fremd');
  await expect(page.getByText('Die Datei ist gerade woanders geöffnet')).toBeVisible();
  await expect(page.getByText('Lena · PC-ARBEITSZIMMER · seit 08:12.')).toBeVisible();
  await page.getByLabel('Haushalts-Passphrase').fill('beispielhaushalt');
  await page.getByRole('button', { name: 'Nur ansehen' }).click();
  await expect(page.getByText('Nur zum Ansehen geöffnet').first()).toBeVisible();

  await page.getByRole('navigation').getByRole('button', { name: 'Einstellungen' }).click();
  await page.getByRole('tab', { name: 'Daten und Sicherung' }).click();
  await expect(page.getByRole('button', { name: 'Jetzt sichern' })).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Ziel wählen' })).toBeDisabled();
  await expect(page.getByLabel('Automatisch sperren nach')).toBeDisabled();
});

test('woanders geöffnet: „Sperre übernehmen“ öffnet normal', async ({ page }) => {
  await oeffne(page, 'zustand=fremd&veraltet=1');
  await expect(page.getByText('vermutlich nicht richtig geschlossen')).toBeVisible();
  await page.getByLabel('Haushalts-Passphrase').fill('beispielhaushalt');
  await page.getByRole('button', { name: 'Sperre übernehmen' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Start' })).toBeVisible();
  await expect(page.getByText('Nur zum Ansehen geöffnet')).toHaveCount(0);
});

test('neuen Haushalt anlegen: Prüfungen und Erfolg', async ({ page }) => {
  await oeffne(page, 'zustand=neu');
  await page.getByLabel('Name des Haushalts').fill('Probe');
  await page.getByLabel('Haushalts-Passphrase').fill('kurz');
  await page.getByLabel('Passphrase wiederholen').fill('kurz');
  await page.getByRole('button', { name: 'Haushalt anlegen' }).click();
  await expect(page.getByRole('alert')).toHaveText('Die Passphrase braucht mindestens 8 Zeichen.');

  await page.getByLabel('Haushalts-Passphrase').fill('lang-genug-1');
  await page.getByLabel('Passphrase wiederholen').fill('lang-genug-2');
  await page.getByRole('button', { name: 'Haushalt anlegen' }).click();
  await expect(page.getByRole('alert')).toHaveText('Die beiden Passphrasen sind nicht gleich.');

  await page.getByLabel('Passphrase wiederholen').fill('lang-genug-1');
  await page.getByRole('button', { name: 'Haushalt anlegen' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Start' })).toBeVisible();
});

test('Tastatur: Tab erreicht die Seitenleiste, Enter öffnet das Seitenpanel, Esc schließt es', async ({ page }) => {
  await oeffneSeite(page, 'konten');

  await page.keyboard.press('Tab');
  expect(await page.evaluate(() => document.activeElement?.closest('nav')?.getAttribute('aria-label'))).toBe(
    'Bereiche',
  );

  // Weiter mit Tab bis zur ersten Kontozeile
  let aufZeile = false;
  for (let i = 0; i < 40 && !aufZeile; i++) {
    await page.keyboard.press('Tab');
    aufZeile = await page.evaluate(() => document.activeElement?.hasAttribute('data-konto-zeile') ?? false);
  }
  expect(aufZeile, 'Tab erreicht eine Kontozeile').toBe(true);
  const zeile = await page.evaluate(() => document.activeElement?.getAttribute('data-konto-zeile'));

  await page.keyboard.press('Enter');
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toBeVisible();
  await expect(panel.locator('[data-kennzahl]').first()).toHaveAttribute('data-kennzahl', `kontostand:${zeile}`);
  // Die Liste bleibt sichtbar.
  await expect(page.locator('[data-konto-zeile]').first()).toBeVisible();

  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);
  await expect(page.locator(`[data-konto-zeile="${zeile}"]`)).toBeFocused();

  // Das × schließt ebenfalls.
  await page.locator('[data-konto-zeile]').first().click();
  await panel.getByRole('button', { name: 'Schließen' }).click();
  await expect(panel).toHaveCount(0);
});

test('Start: Kontozeile springt zu Geld › Konten mit diesem Konto im Seitenpanel', async ({ page }) => {
  await oeffneSeite(page, 'start');
  const zeile = page.locator('.kontozeile').nth(2);
  const name = (await zeile.locator('.kontozeile__name').textContent()) ?? '';
  const stand = (await zeile.locator('[data-kennzahl]').textContent()) ?? '';
  await zeile.click();
  await expect(page.getByRole('heading', { level: 1, name: 'Geld' })).toBeVisible();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByRole('heading', { level: 2 })).toContainText(name);
  await expect(panel.locator('[data-kennzahl]').first()).toHaveText(stand);
});

test('Start: „Wie gerechnet?“ zeigt den Rechenweg, daneben steht „Zu erledigen“', async ({ page }) => {
  await oeffneSeite(page, 'start');
  await expect(page.locator('[data-zu-erledigen]')).toBeVisible();
  await page.getByRole('button', { name: 'Wie gerechnet?' }).first().click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.locator('.rechenweg li')).not.toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Wie gerechnet?' }).first()).toBeFocused();
});

test('Reiter: Monatsabschluss ist verfügbar (P2), Konten bleibt der erste', async ({ page }) => {
  // Bis P2 war Monatsabschluss der letzte ausgegraute Reiter („folgt“) im Bereich Geld.
  await oeffneSeite(page, 'konten');
  const reiter = page.getByRole('tab', { name: /Monatsabschluss/ });
  await expect(reiter).not.toHaveAttribute('aria-disabled', 'true');
  await expect(page.getByRole('tab', { name: 'Konten' })).toHaveAttribute('aria-selected', 'true');
});

test('Suchen und Strg K öffnen die Suche', async ({ page }) => {
  await oeffneSeite(page, 'start');
  await page.getByRole('button', { name: /Suchen/ }).click();
  await expect(page.getByRole('dialog', { name: 'Suchen' })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  // Auf langsamen Rechnern kann der erste Tastendruck noch in das Schließen fallen – dann erneut.
  await expect(async () => {
    await page.keyboard.press('Control+k');
    await expect(page.getByRole('combobox', { name: 'Suchbegriff' })).toBeFocused({ timeout: 1000 });
  }).toPass({ timeout: 8000 });
});

test('Sicherung: sichern, prüfen und Sperrzeit ändern', async ({ page }) => {
  await oeffneSeite(page, 'sicherung');
  await page.getByRole('button', { name: 'Jetzt sichern' }).click();
  await expect(page.locator('[data-meldung="info"]')).toBeVisible();
  await page.getByRole('button', { name: 'Sicherung prüfen' }).click();
  await expect(page.locator('[data-meldung="gut"]')).toBeVisible();

  const auswahl = page.getByLabel('Automatisch sperren nach');
  await expect(auswahl.locator('option')).toHaveText(['5 Minuten', '15 Minuten', '30 Minuten', '60 Minuten']);
  await auswahl.selectOption('30');
  await expect(auswahl).toHaveValue('30');
});

test('Sperren-Knopf und automatisches Sperren führen zum Entsperren-Bildschirm', async ({ page }) => {
  await page.clock.install();
  await oeffneSeite(page, 'start');
  // Nach 14 Minuten ohne Eingabe ist noch offen, nach 15 gesperrt.
  await page.clock.fastForward('14:00');
  await expect(page.getByRole('heading', { level: 1, name: 'Start' })).toBeVisible();
  await page.clock.fastForward('01:30');
  await expect(page.getByLabel('Haushalts-Passphrase')).toBeVisible();

  await page.getByLabel('Haushalts-Passphrase').fill('beispielhaushalt');
  await page.getByRole('button', { name: 'Öffnen' }).click();
  await page.getByRole('navigation').getByRole('button', { name: 'Sperren' }).click();
  await expect(page.getByLabel('Haushalts-Passphrase')).toBeVisible();
});
