import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffne } from './hilfen';

// Schritt 10 · B2a · Budgetlinie ziehen: Vorschau → Übernehmen → Rückgängig, und die Balken der
// Budgets auf dem Start. Daten: vorschau-daten.json › budget; `&szenario=dezember` ist der
// 16.12.2026 (mitten im Monat, mit Hochrechnung). Die Vorschau rechnet nichts – jede Wirkung hat
// der Kern je Betrag vorbereitet; „Übernehmen“ gilt bis zum Neuladen.

async function monatsblatt(page: Page, breite = 1440, thema: 'light' | 'dark' = 'light'): Promise<void> {
  await page.setViewportSize({ width: breite, height: 1000 });
  await page.emulateMedia({ colorScheme: thema });
  await oeffne(page, 'zustand=offen&seite=plan&szenario=dezember');
  await page.locator('[data-budget-aendern]').first().waitFor();
}

async function gleicheZahlGleicherWert(page: Page): Promise<void> {
  for (const [name, texte] of Object.entries(await kennzahlen(page))) expect(new Set(texte).size, name).toBe(1);
}

test('Monatsblatt: Balken je Budget; Ziehen zeigt nur die Wirkung, „Zurücksetzen“ verwirft', async ({ page }) => {
  await monatsblatt(page);
  // Jedes Budget hat seinen Balken: verbraucht, Budgetlinie – und die Hochrechnung, wo es eine gibt.
  await expect(page.locator('.blatt__budget [data-budget-balken]')).toHaveCount(3);
  const erste = page.locator('.blatt__budget').first();
  await expect(erste.locator('[data-budget-hoch]')).toHaveCount(1);
  await expect(erste.locator('[data-budget-balken]')).toHaveAttribute('aria-label', /verbraucht, bei diesem Tempo etwa/);
  const plan = page.locator('[data-kennzahl$=":posten:13:plan"]').first();
  const vorher = await plan.innerText();

  await erste.locator('[data-budget-aendern]').click();
  const regler = page.locator('[data-budget-regler]');
  await expect(regler).toHaveAttribute('data-veraendert', 'nein');
  await expect(regler.locator('[data-budget-uebernehmen]')).toBeDisabled();
  const betrag = await regler.locator('[data-budget-betrag]').innerText();

  // Mit der Maus ziehen: Der Griff ist ein Schiebefeld über dem Balken.
  const schieber = regler.locator('[data-budget-schieber]');
  const r = (await schieber.boundingBox())!;
  const griff = Number(await schieber.inputValue()) / Number(await schieber.getAttribute('max'));
  await page.mouse.move(r.x + 7 + (r.width - 14) * griff, r.y + r.height / 2);
  await page.mouse.down();
  await page.mouse.move(r.x + r.width * 0.75, r.y + r.height / 2, { steps: 5 });
  await page.mouse.up();
  await expect(regler).toHaveAttribute('data-veraendert', 'ja');
  await expect(regler.locator('[data-budget-betrag]')).not.toHaveText(betrag);
  await expect(regler.locator('[data-budget-bisher]')).toHaveText(`bisher ${betrag}`);
  await expect(regler).toContainText('Vorschau – noch nicht gespeichert');
  const wirkung = regler.locator('[data-budget-wirkung]');
  await expect(wirkung).toContainText('Noch frei bis Monatsende');
  await expect(wirkung).toContainText('Bei diesem Tempo: etwa');
  await expect(wirkung).toContainText(/Übrig laut Plan: .* statt /);
  // Nichts gespeichert: Die Zeile des Monatsblatts zeigt weiter den alten Betrag – und keine Zahl
  // steht zweimal mit verschiedenem Wert da.
  await expect(plan).toHaveText(vorher);
  await gleicheZahlGleicherWert(page);

  await regler.locator('[data-budget-zuruecksetzen]').click();
  await expect(regler).toHaveAttribute('data-veraendert', 'nein');
  await expect(regler.locator('[data-budget-betrag]')).toHaveText(betrag);
  await expect(regler).not.toContainText('Vorschau – noch nicht gespeichert');
});

// Nacharbeiten zu Schritt 10: Ein glattes Budget steht überall ohne Cent, alles Gebuchte und
// jeder feste Posten mit Cent. Die Texte kommen fertig aus dem Kern (plan::plan_anzeige).
test('Budgets ohne Cent: Monatsblatt und „Budgets im Blick“ zeigen „850 €“, feste Posten und Ist bleiben mit Cent', async ({ page }) => {
  await monatsblatt(page);
  const budgets = page.locator('[data-kennzahl*=":posten:"][data-kennzahl$=":plan"]');
  const zeile = page.locator('[data-kennzahl$=":posten:13:plan"]').first();
  await expect(zeile).toHaveText('850 €');
  // Summe der Gruppe „Budgets“ in derselben Form, die anderen Gruppen mit Cent.
  await expect(page.locator('[data-kennzahl$=":budget:plan"]').first()).toHaveText(/^[\d.]+ €$/);
  await expect(page.locator('[data-kennzahl$=":fest:plan"]').first()).toHaveText(/,\d\d €$/);
  await expect(page.locator('[data-kennzahl$=":einnahmen:plan"]').first()).toHaveText(/,\d\d €$/);
  // Unter den Plan-Zahlen der Posten sind genau die drei Budgets glatt; feste Posten tragen Cent, Ist-Beträge immer.
  expect(await budgets.count()).toBeGreaterThan(5);
  const texte = await budgets.allInnerTexts();
  expect(texte.filter((t) => /,\d\d €$/.test(t)).length, 'feste Posten mit Cent').toBeGreaterThan(3);
  expect(texte.filter((t) => /^[\d.]+ €$/.test(t)).length, 'drei glatte Budgets').toBe(3);
  for (const ist of await page.locator('[data-kennzahl*=":posten:"][data-kennzahl$=":ist"]').allInnerTexts()) expect(ist).toMatch(/,\d\d €$/);
  await gleicheZahlGleicherWert(page);

  await oeffne(page, 'zustand=offen&seite=start&szenario=dezember');
  const kachel = page.locator('[data-start-kachel="budgets_im_blick"]');
  await expect(kachel.locator('[data-kennzahl$=":posten:13:plan"]')).toHaveText('850 €');
  for (const plan of await kachel.locator('[data-kennzahl$=":plan"]').allInnerTexts()) expect(plan).toMatch(/^[\d.]+ €$/);
  for (const ist of await kachel.locator('[data-kennzahl$=":ist"]').allInnerTexts()) expect(ist).toMatch(/,\d\d €$/);
  await gleicheZahlGleicherWert(page);
});

test('Monatsblatt mit der Tastatur: Pfeile verschieben, „Übernehmen“ speichert, „Rückgängig“ nimmt zurück', async ({ page }) => {
  await monatsblatt(page);
  const plan = page.locator('[data-kennzahl$=":posten:13:plan"]').first();
  const vorher = await plan.innerText();
  await page.locator('[data-budget-aendern]').first().focus();
  await page.keyboard.press('Enter');
  const regler = page.locator('[data-budget-regler]');
  const schieber = regler.locator('[data-budget-schieber]');
  await schieber.focus();
  const wert = Number(await schieber.inputValue());
  const schritt = Number(await schieber.getAttribute('step'));
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  await expect(schieber).toHaveValue(String(wert + 2 * schritt));
  await expect(schieber).toHaveAttribute('aria-valuetext', /^[\d.]+ €$/);
  await expect(regler).toHaveAttribute('data-veraendert', 'ja');
  const neu = await regler.locator('[data-budget-betrag]').innerText();

  await regler.locator('[data-budget-uebernehmen]').click();
  await expect(regler).toHaveCount(0);
  const meldung = page.locator('[data-meldung-art]').last();
  await expect(meldung).toContainText(`Budget Lebensmittel: ${neu} statt`);
  await expect(plan).not.toHaveText(vorher);
  // Der Balken folgt dem neuen Budget.
  await expect(page.locator('.blatt__budget').first().locator('[data-budget-balken]')).toHaveAttribute('aria-label', new RegExp(`von ${neu.replace('.', '\\.')} verbraucht`));

  await meldung.getByRole('button', { name: 'Rückgängig' }).click();
  await expect(page.locator('[data-meldung-art]').last()).toContainText('Zurückgenommen: Budget Lebensmittel steht wieder auf');
  await expect(plan).toHaveText(vorher);
});

test('Start › „Budgets im Blick“: Balken aus dem Kern, Budget ziehen in der Kachel', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await oeffne(page, 'zustand=offen&seite=start&szenario=dezember');
  const kachel = page.locator('[data-start-kachel="budgets_im_blick"]');
  await expect(kachel.locator('[data-budget-balken]')).toHaveCount(3);
  // Verbraucht, hochgerechnet und Budgetlinie sind gesetzte Breiten – nichts davon rechnet die Oberfläche.
  const balken = kachel.locator('[data-budget="13"] [data-budget-balken]');
  await expect(balken.locator('[data-budget-verbraucht]')).toHaveAttribute('style', /width: [\d.]+%/);
  await expect(balken.locator('[data-budget-hoch]')).toHaveAttribute('style', /width: 100%/);
  await expect(balken.locator('[data-budget-linie]')).toHaveAttribute('style', /left: [\d.]+%/);
  await gleicheZahlGleicherWert(page);

  await kachel.locator('[data-budget="13"] [data-budget-aendern]').click();
  const regler = kachel.locator('[data-budget-regler]');
  await regler.locator('[data-budget-schieber]').focus();
  await page.keyboard.press('ArrowLeft');
  await expect(regler).toHaveAttribute('data-veraendert', 'ja');
  await expect(regler.locator('[data-budget-wirkung]')).toContainText('Übrig laut Plan');
  await gleicheZahlGleicherWert(page);
  const neu = await regler.locator('[data-budget-betrag]').innerText();
  await regler.locator('[data-budget-uebernehmen]').click();
  await expect(page.locator('[data-meldung-art]').last()).toContainText(`Budget Lebensmittel: ${neu} statt`);
  await expect(kachel.locator('[data-budget-regler]')).toHaveCount(0);
  // Höchstens ein roter Hauptknopf – der Regler bringt keinen mit.
  expect(await page.locator('main .knopf--haupt').count()).toBeLessThanOrEqual(1);
});

test('900 px: Regler ohne seitliches Überlaufen', async ({ page }) => {
  await monatsblatt(page, 900);
  await page.locator('[data-budget-aendern]').first().click();
  await page.locator('[data-budget-regler]').waitFor();
  const masse = await page.evaluate(() => [document.documentElement.scrollWidth, document.documentElement.clientWidth]);
  expect(masse[0]).toBeLessThanOrEqual(masse[1] ?? 0);
});

test.describe('Bildvergleich Budget', () => {
  test('budget-regler-monatsblatt', async ({ page }) => {
    await monatsblatt(page);
    await page.locator('[data-budget-aendern]').first().click();
    const schieber = page.locator('[data-budget-schieber]');
    await schieber.focus();
    for (let i = 0; i < 3; i += 1) await page.keyboard.press('ArrowRight');
    await expect(page.locator('[data-budget-regler]')).toHaveAttribute('data-veraendert', 'ja');
    await expect(page.locator('[data-budget-wirkung]')).not.toHaveClass(/wartet/);
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('budget-regler-monatsblatt.png', { fullPage: true });
  });

  test('budget-kachel-dunkel', async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 1000 });
    await page.emulateMedia({ colorScheme: 'dark' });
    await oeffne(page, 'zustand=offen&seite=start&szenario=dezember');
    const kachel = page.locator('[data-start-kachel="budgets_im_blick"]');
    await kachel.locator('[data-budget="13"] [data-budget-aendern]').click();
    await kachel.locator('[data-budget-schieber]').focus();
    await page.keyboard.press('ArrowLeft');
    await expect(kachel.locator('[data-budget-regler]')).toHaveAttribute('data-veraendert', 'ja');
    await expect(kachel.locator('[data-budget-wirkung]')).not.toHaveClass(/wartet/);
    await expect(kachel).toHaveScreenshot('budget-kachel-dunkel.png', { maxDiffPixelRatio: 0.02 });
  });

  test('budget-dialog-900', async ({ page }) => {
    await page.setViewportSize({ width: 900, height: 1000 });
    await oeffne(page, 'zustand=offen&seite=auswertungen');
    await page.locator('[data-ansicht="durchsehen"]').click();
    await page.locator('[data-drill-zeile="kategorie:10"]').click({ button: 'right' });
    await page.getByRole('menu').getByRole('menuitem', { name: 'Budget festlegen …' }).click();
    await page.locator('[data-budget-dialog] [data-budget-wirkung]').waitFor();
    await expect(page).toHaveScreenshot('budget-dialog-900.png');
  });
});
