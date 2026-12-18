import { expect, test } from '@playwright/test';
import { oeffne, oeffneSeite } from './hilfen';

// Nach Esc oder × steht der Fokus wieder auf dem Knopf, der den Dialog geöffnet
// hat (teile/Dialog.tsx) – wer eine lange Liste abarbeitet, muss nicht wieder von oben tabben.
// Gibt es den Auslöser nicht (z. B. Strg K), steht der Fokus auf dem Seitentitel.

test('„+ Neu“: Esc gibt den Fokus an den Knopf zurück', async ({ page }) => {
  await oeffneSeite(page, 'start');
  const neu = page.getByRole('button', { name: '+ Neu' });
  await neu.focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('dialog[open]')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  await expect(neu).toBeFocused();
});

test('Vertrag anlegen: × gibt den Fokus an den Knopf zurück', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=vertraege');
  const knopf = page.getByRole('button', { name: 'Vertrag anlegen', exact: true });
  await knopf.click();
  const dialog = page.locator('dialog[open]');
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: 'Schließen' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(knopf).toBeFocused();
});

test('Auswertungen: nach dem Wertdialog steht der Fokus wieder auf dem Wert', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=auswertungen');
  // Einstieg der Seite ist „Ausgaben durchsehen“; diese Tests gelten der Ansicht mit Diagramm.
  await page.locator('[data-ansicht="ausgaben_kategorie"]').click();
  const wert = page.locator('[data-haupt-diagramm] [role="button"]').first();
  await wert.focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-wert-dialog]')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-wert-dialog]')).toHaveCount(0);
  await expect(wert).toBeFocused();
  // Weiter mit Tab: der nächste Wert, nicht der Anfang der Seite.
  await page.keyboard.press('Tab');
  await expect(page.locator('[data-haupt-diagramm] [role="button"]').nth(1)).toBeFocused();
});

test('Strg K ohne Auslöser: Fokus danach auf „Suchen oder fragen“ in der Kopfleiste', async ({ page }) => {
  await oeffneSeite(page, 'start');
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press('Control+k');
  await expect(page.getByRole('combobox', { name: 'Suchbegriff' })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  // Strg K gilt als Weg über den Knopf in der Kopfleiste; dorthin kehrt der Fokus zurück.
  await expect(page.locator('.kopfleiste').getByRole('button', { name: /Suchen oder fragen/ })).toBeFocused();
});
