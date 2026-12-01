import { expect, test, type Page } from '@playwright/test';
import { oeffneSeite } from './hilfen';

// U2 · Zählerstand per Foto: „Foto ablesen“ im Seitenpanel des Zählers, Rückfrage, Foto als Beleg.
// Die Vorschau „wählt“ das erfundene Beispielfoto; was daraus wird, hat der Kern durchgespielt
// (crates/kern/src/vorschau_daten/besitz.rs).

async function oeffneEnergie(page: Page, fall = '') {
  await oeffneSeite(page, `besitz&reiter=energie${fall ? `&zaehlerfoto=${fall}` : ''}`);
  await page.locator('section[data-zaehler]').first().waitFor();
}

async function fotoAblesen(page: Page) {
  await page.getByRole('button', { name: 'Foto ablesen' }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByRole('heading', { name: 'Foto ablesen · Strom Wohnung' })).toBeVisible();
  await panel.getByRole('button', { name: 'Foto wählen …' }).click();
  await panel.locator('[data-foto-ergebnis]').waitFor();
  return panel;
}

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

test.describe('Bildvergleich Zählerfoto', () => {
  test('energie-foto-panel', async ({ page }) => {
    await oeffneEnergie(page);
    await fotoAblesen(page);
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('energie-foto-panel.png', { fullPage: true });
  });

  test('energie-foto-beleg', async ({ page }) => {
    await oeffneEnergie(page);
    await fotoAblesen(page);
    // Der Dialog liegt über der Liste: erst schließen, dann das Foto in der Ablesung öffnen.
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: 'Foto der Ablesung vom 30.11.2026 ansehen' }).click();
    const bild = page.locator('[data-seitenpanel] .ef-bild img');
    await expect(bild).toBeVisible();
    await expect.poll(() => bild.evaluate((b) => (b as HTMLImageElement).naturalWidth)).toBeGreaterThan(0);
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('energie-foto-beleg.png', { fullPage: true });
  });

  test('energie-foto-rueckfrage', async ({ page }) => {
    await oeffneEnergie(page, 'rueckfrage');
    await fotoAblesen(page);
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('energie-foto-rueckfrage.png', { fullPage: true });
  });

  test('energie-foto-dunkel-schmal', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.setViewportSize({ width: 900, height: 900 });
    await oeffneEnergie(page, 'rueckfrage');
    await fotoAblesen(page);
    await ohneUeberlauf(page, 'Rückfrage im Panel');
    await page.mouse.move(450, 895);
    await expect(page).toHaveScreenshot('energie-foto-dunkel-schmal.png', { fullPage: true });
  });
});

test('Eindeutig gelesen: Ablesung mit Foto als Beleg, Sprung in den Eingang', async ({ page }) => {
  await oeffneEnergie(page);
  const karte = page.locator('section[data-zaehler]').first();
  await expect(karte.getByRole('button', { name: /^Foto der Ablesung/ })).toHaveCount(0);
  const panel = await fotoAblesen(page);
  await expect(panel.locator('[data-foto-ergebnis="gut"] .hinweis')).toHaveText(
    'Zählerstand 43.935,5 kWh vom 30.11.2026 (Aufnahmedatum des Fotos) bei „Strom Wohnung“ eingetragen; das Foto ist der Beleg.',
  );
  // Die Karte zeigt die neue Ablesung mit Foto; das Panel listet sie unter „Ablesungen mit Foto“.
  await expect(karte.locator('.bz-ablesung').first()).toContainText('30.11.2026');
  await expect(karte.locator('.bz-ablesung').first()).toContainText('43.935,5 kWh');
  await expect(panel.locator('.ef-zeile')).toHaveCount(1);
  await panel.getByRole('button', { name: 'Foto ansehen', exact: true }).click();
  const beleg = page.locator('[data-seitenpanel]');
  await expect(beleg.getByRole('heading', { name: 'Foto der Ablesung vom 30.11.2026' })).toBeVisible();
  await expect(beleg).toContainText('Aufgenommen · 30.11.2026 (laut Foto)');
  await expect(beleg).toContainText('Ablesung · 43.935,5 kWh am 30.11.2026');
  await beleg.getByText('Gelesener Text').click();
  await expect(beleg.locator('.bz-text')).toContainText('0 4 3 9 3 5 5 kWh');
  await beleg.getByRole('button', { name: 'Im Eingang →' }).click();
  await expect(page).toHaveURL(/seite=eingang/);
});

test('Rückfrage im Panel: ein Klick trägt den gewählten Stand ein', async ({ page }) => {
  await oeffneEnergie(page, 'rueckfrage');
  const panel = await fotoAblesen(page);
  const frage = panel.getByRole('region', { name: 'Rückfrage zum Foto' });
  await expect(frage).toContainText('Mehrere Zahlen kommen als Stand in Frage: 43.935,5 kWh, 43.941 kWh.');
  await expect(frage.getByRole('button')).toHaveText(['43.935,5 kWh', '43.941 kWh', 'Selbst eintragen']);
  await frage.getByRole('button', { name: '43.935,5 kWh' }).click();
  await expect(panel.locator('[data-foto-ergebnis="gut"]')).toContainText('nach Rückfrage eingetragen');
  await expect(panel.getByRole('region', { name: 'Rückfrage zum Foto' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Foto der Ablesung vom 30.11.2026 ansehen' })).toBeVisible();
});

test('„Selbst eintragen“: Formular mit dem Aufnahmetag, Stand wird geprüft', async ({ page }) => {
  await oeffneEnergie(page, 'rueckfrage');
  const panel = await fotoAblesen(page);
  await panel.getByRole('button', { name: 'Selbst eintragen' }).click();
  const formular = panel.getByRole('form', { name: 'Stand selbst eintragen' });
  await expect(formular.getByLabel('Tag')).toHaveValue('30.11.2026');
  await formular.getByLabel('Stand in kWh').fill('viel');
  await formular.getByRole('button', { name: 'Eintragen' }).click();
  await expect(formular.getByRole('alert')).toContainText('Den Zählerstand bitte als Zahl angeben');
  await formular.getByLabel('Stand in kWh').fill('43.936');
  await formular.getByRole('button', { name: 'Eintragen' }).click();
  await expect(panel.locator('[data-foto-ergebnis] .hinweis')).toHaveText('In der Vorschau wird nichts gespeichert.');
});

test('Nur ansehen: kein „Foto ablesen“', async ({ page }) => {
  await oeffne(page);
  await expect(page.getByRole('button', { name: 'Foto ablesen' })).toHaveCount(0);
});

async function oeffne(page: Page) {
  await page.goto('/?zustand=offen&nurlesen=1&seite=besitz&reiter=energie');
  await page.locator('section[data-zaehler]').first().waitFor();
}
