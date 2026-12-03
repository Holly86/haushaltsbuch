import { expect, test, type Page } from '@playwright/test';
import { oeffne } from './hilfen';

// Review 3, Befund 3: Jede Seite zeigt bei einem Ladefehler „Diese Seite konnte nicht geladen werden“
// mit „Erneut laden“ – auch Seiten, die mit Angaben laden (Monat, Jahr, Filter). Nachgespielt mit einem
// Aufruf, der in der Vorschau eine Zeit lang absichtlich scheitert (`?fehlschlag=befehl:ms[:erst nach ms]`).

const SEITEN: { name: string; adresse: string; befehl: string; inhalt: string }[] = [
  { name: 'Buchungen', adresse: 'seite=geld&reiter=buchungen', befehl: 'buchungen_ansicht', inhalt: '[data-buchung-zeile]' },
  { name: 'Monatsabschluss', adresse: 'seite=geld&reiter=monatsabschluss', befehl: 'abschluss_ansicht', inhalt: '[data-monat-titel]' },
  { name: 'Monatsblatt', adresse: 'seite=plan&reiter=monatsblatt', befehl: 'plan_monatsblatt', inhalt: '[data-plan-posten]' },
  { name: 'Betriebe', adresse: 'seite=steuern&reiter=betriebe', befehl: 'betriebe_ansicht', inhalt: '[data-kennzahl]' },
  { name: 'Übergabe an WISO', adresse: 'seite=steuern&reiter=übergabe-an-wiso', befehl: 'uebergabe_ansicht', inhalt: '.ub-seite' },
  { name: 'Steuermappe', adresse: 'seite=steuern&reiter=steuermappe', befehl: 'steuermappe_ansicht', inhalt: '[data-kennzahl]' },
  { name: 'Belege', adresse: 'seite=besitz&reiter=belege', befehl: 'besitz_belege', inhalt: '[data-beleg-zeile]' },
];

async function erneutLaden(page: Page): Promise<void> {
  const fehler = page.locator('[data-lade-fehler]');
  // Die Störung ist vorbei: „Erneut laden“ holt die Seite.
  await page.waitForTimeout(1600);
  await fehler.getByRole('button', { name: 'Erneut laden' }).click();
  await expect(fehler).toHaveCount(0);
}

for (const s of SEITEN) {
  test(`${s.name}: Ladefehler mit „Erneut laden“, danach die Seite`, async ({ page }) => {
    await oeffne(page, `zustand=offen&${s.adresse}&fehlschlag=${s.befehl}:1500`);
    const fehler = page.locator('[data-lade-fehler]');
    await expect(fehler).toBeVisible();
    await expect(fehler).toContainText('Diese Seite konnte nicht geladen werden.');
    await expect(fehler.getByRole('button', { name: 'Erneut laden' })).toBeVisible();
    // Der Satz steht genau einmal da.
    await expect(page.getByText('scheitert absichtlich')).toHaveCount(1);
    await erneutLaden(page);
    await expect(page.locator(s.inhalt).first()).toBeVisible();
  });
}

test('Buchungen: scheitert der Wechsel des Monats, bleiben Monat und Person in der Kopfleiste', async ({ page }) => {
  // Erst nach 2,5 s scheitert der Aufruf (1,5 s lang): Die Seite war schon einmal geladen.
  await oeffne(page, 'zustand=offen&seite=geld&reiter=buchungen&fehlschlag=buchungen_ansicht:1500:2500');
  await page.locator('[data-buchung-zeile]').first().waitFor();
  await page.waitForTimeout(2600);
  const kopf = page.locator('#kopf-kontext');
  const zeitraum = kopf.getByRole('combobox', { name: 'Zeitraum' });
  const vorher = await zeitraum.inputValue();
  await kopf.getByRole('button', { name: 'Monat zurück' }).click();
  const fehler = page.locator('[data-lade-fehler]');
  await expect(fehler).toBeVisible();
  await expect(fehler.getByRole('button', { name: 'Erneut laden' })).toBeVisible();
  // Kontext bleibt stehen.
  await expect(zeitraum).toBeVisible();
  await expect(kopf.getByRole('combobox', { name: 'Person' })).toBeVisible();
  await expect(page).toHaveScreenshot('buchungen-ladefehler.png');
  await erneutLaden(page);
  await expect(page.locator('[data-buchung-zeile]').first()).toBeVisible();
  await expect(zeitraum).toHaveValue(vorher);
});
