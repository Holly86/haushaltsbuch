import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffneSeite, unterseite } from './hilfen';

// Schritt 9 · K: Kredite im Vermögensverlauf (Plan › Ziele) und Zinsvergleich mit der Bundesbank
// (Verträge › Vergleichen). Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json).

async function abschnittOeffnen(page: Page, name: string) {
  const knopf = page.getByRole('region', { name }).locator('.abschnitt__knopf').first();
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
}

async function oeffneVerlauf(page: Page) {
  await oeffneSeite(page, 'plan&reiter=ziele');
  await page.locator('[data-ziel]').first().waitFor();
  await abschnittOeffnen(page, 'Vermögen und Schulden je Monatsende');
  return page.getByRole('region', { name: 'Vermögen und Schulden je Monatsende' });
}

async function oeffneVergleichen(page: Page) {
  await oeffneSeite(page, 'vertraege');
  if (!(await page.getByRole('navigation', { name: 'Bereiche' }).isVisible())) {
    await page.getByRole('button', { name: 'Menü ausklappen' }).click();
  }
  await unterseite(page, 'Vergleichen').click();
  await page.locator('[data-bundesbank]').waitFor();
}

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

test('Verlauf: Restschuld des Autokredits bei den Schulden, Ausblick bis zur letzten Rate', async ({ page }) => {
  // Restschuld am Vertrag (Stand heute, 30.11.2026).
  await oeffneSeite(page, 'vertraege');
  await page.locator('[data-vertragsliste]').getByRole('button', { name: /^Autokredit/ }).click();
  const restschuld = page.locator('[data-kennzahl="vertrag_restschuld:1"]').first();
  await expect(restschuld).toBeVisible();
  const wert = (await restschuld.textContent())?.trim() ?? '';
  expect(wert).toMatch(/^\d{1,3}(\.\d{3})*,\d{2} €$/);

  const verlauf = await oeffneVerlauf(page);
  // November 2026 (Stichtag heute): dieselbe Restschuld im Rechenweg der Schulden – per Tastatur geöffnet.
  const november = verlauf.getByRole('row', { name: /November 2026/ });
  await november.getByRole('button', { name: 'November 2026' }).focus();
  await page.keyboard.press('Enter');
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('Autokredit – Restschuld laut Tilgungsplan');
  await expect(panel).toContainText(`−${wert}`);
  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);

  // Ausblick: nur Jahresenden, nur Restschulden, mit der letzten Rate und dem, was danach frei wird.
  await expect(verlauf.locator('.verlauf-trenner')).toContainText('Ab Dezember 2027 nur Jahresenden');
  const ausblick = verlauf.locator('[data-ausblick]');
  await expect(ausblick).toHaveCount(2);
  await expect(ausblick.first()).toContainText('Dezember 2027');
  await expect(ausblick.first()).toContainText('Tilgungsplan');
  await expect(ausblick.last()).toContainText('Dezember 2028');
  await expect(ausblick.last().locator('[data-verlauf-marke]')).toHaveText(
    'Autokredit: letzte Rate am 01.12.2028 – danach frei: 289,00 €/Monat',
  );
  await expect(verlauf.locator('[data-kennzahl="schulden:2028-12"]')).toHaveText('0,00 €');
  // Ohne Kontostände kein Guthaben und kein Vermögen – eine Lücke statt einer erfundenen Zahl.
  await expect(ausblick.first().locator('td').first()).toHaveText('–');
  await ausblick.first().getByRole('button', { name: 'Dezember 2027' }).click();
  await expect(panel).toContainText('nur Restschulden laut Tilgungsplan');
  await page.keyboard.press('Escape');

  const alle = await kennzahlen(page);
  for (const [name, texte] of Object.entries(alle)) {
    expect([...new Set(texte)], `Kennzahl ${name}`).toHaveLength(1);
  }
  await expect(page.locator('[data-verlauf-warnung]')).toHaveCount(0);
});

test('Zinsvergleich: Autokredit gegen den Durchschnitt der Bundesbank, abrufen, Art des Kredits', async ({ page }) => {
  await oeffneVergleichen(page);
  const bereich = page.locator('[data-bundesbank]');
  await expect(bereich.locator('[data-bundesbank-stand]')).toHaveText(
    'Zuletzt abgerufen am 12.11.2026 · Werte bis September 2026',
  );
  const kredit = page.getByRole('region', { name: 'Autokredit: Ihr Zins und der Durchschnitt' });
  await expect(kredit).toContainText('4,79 % Sollzins');
  await expect(kredit).toContainText('4,00 % effektiv · Konsumentenkredite, Zinsbindung 1 bis 5 Jahre · Stand September 2026');
  await expect(kredit.locator('[data-unterschied]')).toHaveText('0,79 Prozentpunkte über dem Durchschnitt');
  await expect(kredit.locator('[data-durchschnitt-satz]')).toContainText(
    'Läge Ihr Zins beim Durchschnitt, zahlten Sie bis zum Ende (letzte Rate 12/2028) etwa 56,77 € weniger Zinsen.',
  );
  // Die Wirkung ist eine Kennzahl mit Rechenweg aus dem Tilgungsplan.
  await kredit.getByRole('button', { name: /56,77 €/ }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('Zinsen von 24 Raten nach dem 01.12.2026 mit Ihrem Sollzins 4,79 %');
  await expect(panel).toContainText('Durchschnitt, wie ein Sollzins gerechnet');
  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);
  // Hinweis: Ein Durchschnitt ist kein Angebot (hinter „?“).
  await bereich.getByRole('button', { name: 'Erklärung: Durchschnittszinsen der Bundesbank' }).click();
  await expect(page.getByText(/Ein Durchschnitt ist kein Angebot/)).toBeVisible();
  await page.keyboard.press('Escape');

  // Von Hand abrufen: Bericht im Abschnitt.
  await bereich.getByRole('button', { name: 'Marktzinsen abrufen' }).click();
  await expect(bereich.locator('[data-bundesbank-bericht="gut"]')).toHaveText(
    '9 Reihen von 9 abgerufen, Stand September 2026.',
  );
  // Art des Kredits am Vertrag: in der Vorschau nur nachgespielt.
  await kredit.getByLabel('Art des Kredits').selectOption('wohnbau');
  await expect(page.locator('[data-meldung="gut"]').first()).toContainText('Vorschau');

  // Die Durchschnitte stehen mit Quelle unter „Am Markt“, aber nicht als Umschulden-Angebot.
  await expect(page.getByRole('region', { name: 'Autokredit gegen den Markt' })).not.toContainText('Deutsche Bundesbank');
  const markt = page.locator('[data-markt]');
  const knopf = markt.locator('.abschnitt__knopf').first();
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
  await expect(markt.locator('tbody tr')).toHaveCount(11);
  await expect(markt).toContainText(
    'Quelle: Deutsche Bundesbank, MFI-Zinsstatistik, Reihe BBIM1.M.DE.B.A2B.I.R.A.2250.EUR.N, Stand September 2026 · abgerufen 12.11.2026 · gültig bis 31.12.2026',
  );

  const alle = await kennzahlen(page);
  for (const [name, texte] of Object.entries(alle)) {
    expect([...new Set(texte)], `Kennzahl ${name}`).toHaveLength(1);
  }
});

test.describe('Bildvergleich Kredite und Zinsen', () => {
  test('kredite-verlauf-ausblick', async ({ page }) => {
    const verlauf = await oeffneVerlauf(page);
    await page.mouse.move(700, 5);
    await expect(verlauf).toHaveScreenshot('kredite-verlauf-ausblick.png');
  });

  test('zinsvergleich-bundesbank', async ({ page }) => {
    await oeffneVergleichen(page);
    await page.mouse.move(700, 5);
    await expect(page.locator('[data-bundesbank]')).toHaveScreenshot('zinsvergleich-bundesbank.png');
  });

  test('zinsvergleich-bundesbank-dunkel-schmal', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.setViewportSize({ width: 900, height: 1000 });
    await oeffneVergleichen(page);
    await ohneUeberlauf(page, 'Vergleichen');
    await page.mouse.move(700, 5);
    await expect(page.locator('[data-bundesbank]')).toHaveScreenshot('zinsvergleich-bundesbank-dunkel-schmal.png');
    await oeffneVerlauf(page);
    await ohneUeberlauf(page, 'Ziele mit Ausblick');
  });
});
