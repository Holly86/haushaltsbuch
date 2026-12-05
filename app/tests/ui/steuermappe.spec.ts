import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffneSeite, unterseite } from './hilfen';

// S1 · Steuermappe (Steuern › Steuermappe). Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json).

async function oeffneMappe(page: Page, zusatz = '') {
  await oeffneSeite(page, `steuern&reiter=steuermappe${zusatz}`);
  await page.locator('[data-fall-zeile]').first().waitFor();
}

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

test.describe('Bildvergleich Steuermappe', () => {
  test('steuermappe', async ({ page }) => {
    await oeffneMappe(page);
    await page.mouse.move(240, 160);
    await expect(page).toHaveScreenshot('steuermappe.png', { fullPage: true });
  });

  test('steuermappe-panel', async ({ page }) => {
    await oeffneMappe(page);
    await page.getByRole('button', { name: /^Elektro Beispiel GmbH/ }).click();
    await page.locator('[data-seitenpanel] [data-zahlung]').waitFor();
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.mouse.move(240, 160);
    await expect(page).toHaveScreenshot('steuermappe-panel.png', { fullPage: true });
  });

  test('steuermappe-dunkel-900px', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.setViewportSize({ width: 900, height: 900 });
    await oeffneMappe(page);
    await page.locator('#kopf-kontext').getByLabel('Person').selectOption({ label: 'Lena' });
    await expect(page.locator('#kopf-kontext').getByLabel('Person').locator('option:checked')).toHaveText('Lena');
    await ohneUeberlauf(page, 'Steuermappe dunkel schmal');
    await page.mouse.move(70, 160);
    await expect(page).toHaveScreenshot('steuermappe-dunkel-900px.png', { fullPage: true });
  });
});

test('Abnahmefall 14: Handwerkerrechnung 480 € zählt 180 € Arbeit, Einzelposten mit Rechenweg', async ({ page }) => {
  await oeffneMappe(page);
  await expect(unterseite(page, 'Steuermappe')).toHaveAttribute('aria-current', 'page');
  // Person und Jahr stehen in der Kopfleiste; der Titel der Mappe neben dem Hauptknopf.
  await expect(page.locator('#kopf-kontext').getByLabel('Person').locator('option:checked')).toHaveText('Tom');
  await expect(page.locator('#kopf-kontext').getByLabel('Jahr').locator('option:checked')).toHaveText('2026');
  await expect(page.getByText('Steuermappe Tom 2026').first()).toBeVisible();
  const zeile = page.locator('[data-summe-zeile="handwerker"]');
  await expect(zeile).toContainText('Handwerkerleistungen (nur Arbeitskosten)');
  await expect(zeile.locator('[data-kennzahl]')).toHaveText('180,00 €');
  // Ganze Zeile → Einzelposten im Seitenpanel, dieselbe Zahl.
  await zeile.click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByText('Elektro Beispiel GmbH · Arbeitskosten von 480,00 €')).toBeVisible();
  const zahlen = await kennzahlen(page);
  for (const [name, texte] of Object.entries(zahlen)) {
    expect(new Set(texte).size, `Kennzahl ${name} überall gleich`).toBe(1);
  }
  // Fall: Zahlung 480 € bleibt Ausgabe, Sprung zur Buchung.
  await page.keyboard.press('Escape');
  await expect(zeile).toBeFocused();
  await page.getByRole('button', { name: /^Elektro Beispiel GmbH/ }).click();
  await expect(panel.getByText('Zählt (Arbeitskosten) · 180,00 €')).toBeVisible();
  await expect(panel.getByText(/Überweisung vom 24\.11\.2026 · −480,00 €/)).toBeVisible();
  await panel.getByRole('button', { name: 'Zahlung 24.11. →' }).click();
  await expect(unterseite(page, 'Buchungen')).toHaveAttribute('aria-current', 'page');
});

test('Prüfliste: Arbeitskosten fehlen, Barzahlung als Hinweis; keine Steuererstattung', async ({ page }) => {
  await oeffneMappe(page);
  // Der Satz steht hinter dem „?“ neben dem Titel der Mappe.
  await page.getByRole('button', { name: 'Erklärung: Was die Steuermappe tut' }).click();
  await expect(page.getByText('berechnet keine Steuer und keine Erstattung')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByText(/Erstattung: \d/)).toHaveCount(0);
  await page.locator('#kopf-kontext').getByLabel('Person').selectOption({ label: 'Lena' });
  await expect(page.locator('#kopf-kontext').getByLabel('Person').locator('option:checked')).toHaveText('Lena');
  const pruef = page.getByRole('region', { name: 'Prüfliste' });
  await expect(pruef.getByText(/Arbeitskosten fehlen/)).toBeVisible();
  await expect(pruef.getByText(/wurde bar bezahlt/)).toBeVisible();
  await expect(page.locator('[data-summe-zeile="handwerker"]')).toContainText('vorläufig');
  // Sprung aus der Prüfliste in den Fall.
  await pruef.getByRole('button', { name: 'Fall ansehen →' }).first().click();
  await expect(page.locator('[data-seitenpanel]').getByText('fehlt – wird nicht geschätzt')).toBeVisible();
});

test('Fall anlegen im Seitenpanel: ein roter Hauptknopf, Liste bleibt sichtbar', async ({ page }) => {
  await oeffneMappe(page);
  await page.getByRole('button', { name: '+ Fall anlegen' }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByLabel('Art')).toHaveValue('handwerker');
  await expect(panel.getByLabel('Davon Arbeitskosten in €')).toBeVisible();
  await panel.getByLabel('Art').selectOption('spende');
  await expect(panel.getByLabel('Zählt in €')).toBeVisible();
  // Genau ein roter Hauptknopf im Dialog (Speichern in der Fußleiste).
  await expect(panel.locator('.knopf--haupt:visible')).toHaveCount(1);
  await expect(panel.locator('.dialog__fuss .knopf--haupt')).toHaveText('Speichern');
  await expect(page.locator('[data-fall-zeile]').first()).toBeVisible();
  await panel.getByLabel('Jahr').fill('');
  await panel.getByRole('button', { name: 'Speichern' }).click();
  await expect(panel.getByRole('alert')).toHaveText('Bitte das Jahr oder das Datum angeben.');
});

test('Vielleicht steuerlich? und Sprung über die Adresse', async ({ page }) => {
  await oeffneMappe(page);
  const karte = page.getByRole('region', { name: 'Vielleicht steuerlich?' });
  // Zugeklappt nennt die Kopfzeile die Zahl der Buchungen; aufklappen zeigt sie.
  await expect(karte.locator('.abschnitt__knopf')).toContainText('2 Buchungen');
  await karte.locator('.abschnitt__knopf').click();
  await expect(karte.locator('[data-vorschlag]')).toHaveCount(2);
  await expect(karte.getByText('Passt zu Kinderbetreuung (Anlage Kind)').first()).toBeVisible();
  await expect(karte.getByRole('button', { name: 'Übernehmen' }).first()).toBeVisible();
  await expect(karte.getByRole('button', { name: 'Nicht steuerlich' }).first()).toBeVisible();

  // ?id= öffnet einen Fall – auch in der Mappe einer anderen Person.
  const id = await page.evaluate(async () => {
    const antwort = await fetch('/vorschau-daten.json');
    const daten = (await antwort.json()) as Record<string, Record<string, { titel: string; id: number }>>;
    return Object.values(daten['steuermappe_faelle'] ?? {}).find((f) => f.titel === 'Schornsteinfeger Beispiel')?.id;
  });
  await oeffneMappe(page, `&id=${id}`);
  await expect(page.locator('#kopf-kontext').getByLabel('Person').locator('option:checked')).toHaveText('Lena');
  await expect(page.locator('[data-seitenpanel]').getByRole('heading', { name: 'Schornsteinfeger Beispiel' })).toBeVisible();
});

test('nur zum Ansehen: keine Knöpfe zum Ändern', async ({ page }) => {
  await oeffneSeite(page, 'steuern&reiter=steuermappe&nurlesen=1');
  await page.locator('[data-fall-zeile]').first().waitFor();
  await expect(page.getByRole('button', { name: '+ Fall anlegen' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Übernehmen' })).toHaveCount(0);
  await page.locator('[data-fall-zeile]').first().click();
  await expect(page.locator('[data-seitenpanel]').getByRole('button', { name: 'Ändern' })).toHaveCount(0);
});
