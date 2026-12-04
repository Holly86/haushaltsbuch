import { expect, test, type Page } from '@playwright/test';
import { oeffne, oeffneSeite } from './hilfen';

// Schritt 8 · R · Versionen und Updates. Die Vorschau spielt die Suche nach (&update=…); geladen oder
// installiert wird nichts. Die laufende Version kommt aus den Beispieldaten des Kerns.

const updates = (page: Page) => page.locator('[aria-label="Updates"]');

async function aufklappen(page: Page) {
  const knopf = updates(page).locator('> .abschnitt__kopf > .abschnitt__knopf');
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
}

async function nachUpdatesSuchen(page: Page) {
  await aufklappen(page);
  await updates(page).getByRole('button', { name: 'Nach Updates suchen' }).click();
}

test('Daten und Sicherung: Version, Suche nach Updates, „Sie haben die neueste Version“', async ({ page }) => {
  await oeffneSeite(page, 'sicherung');
  await expect(updates(page)).toBeVisible();
  // Zu: Kurzzeile mit dem Stand (die Version steht bei „Programmversion und Neuigkeiten“).
  await expect(updates(page).locator('.abschnitt__kurz')).toHaveText('Noch nicht gesucht');
  await nachUpdatesSuchen(page);
  await expect(updates(page).locator('[data-update-text]')).toHaveText('Sie haben die neueste Version.');
  await updates(page).locator('> .abschnitt__kopf > .abschnitt__knopf').click();
  await expect(updates(page).locator('.abschnitt__kurz')).toHaveText('Sie haben die neueste Version');
  await aufklappen(page);
  await expect(updates(page)).toContainText('Zuletzt gesucht: 30.11.2026, 09:12');
  // Die Einstellung steht an ihrem Ort und lässt sich ändern.
  await expect(updates(page)).toContainText('Beim Start suchen');
  await expect(updates(page).getByRole('button', { name: 'Ändern' })).toBeVisible();
  // Kein zweiter roter Hauptknopf auf der Seite.
  await expect(page.locator('main .knopf--haupt')).toHaveCount(1);
});

test('Die Version ist überall dieselbe (Updates, Programmversion, Hilfe)', async ({ page }) => {
  await oeffneSeite(page, 'sicherung');
  await aufklappen(page);
  const version = (await updates(page).locator('[data-update-version]').textContent()) ?? '';
  expect(version).toMatch(/^Version \d+\.\d+\.\d+$/);
  await expect(page.locator('[data-programmversion] .abschnitt__rechts')).toHaveText(version);
  await page.getByRole('navigation', { name: 'Bereiche' }).getByRole('button', { name: 'Hilfe', exact: true }).click();
  const ueber = page.locator('[data-hilfe-ueber]');
  await expect(ueber.locator('.abschnitt__kurz')).toHaveText(version);
  await ueber.locator('.abschnitt__knopf').click();
  await expect(ueber.locator('[data-ueber-version]')).toHaveText(version);
  await expect(ueber).toContainText('GNU General Public License');
  await ueber.getByRole('button', { name: 'Version und Updates →' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Daten und Sicherung' })).toBeVisible();
  await expect(updates(page)).toBeVisible();
});

test('Beim Start gefunden: Meldung mit Sprung, Abschnitt offen mit Neuigkeiten', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=start&update=neu');
  const meldung = page.locator('.meldung', { hasText: 'Version 0.8.1 verfügbar.' });
  await expect(meldung).toBeVisible({ timeout: 5000 });
  await meldung.getByRole('button', { name: 'Neuigkeiten ansehen →' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Daten und Sicherung' })).toBeVisible();
  // Mit Update ist der Abschnitt offen – unabhängig davon, ob er zuletzt zu war.
  const knopf = updates(page).locator('> .abschnitt__kopf > .abschnitt__knopf');
  await expect(knopf).toHaveAttribute('aria-expanded', 'true');
  await expect(updates(page).locator('.abschnitt__status')).toHaveText('Update verfügbar');
  await expect(updates(page).locator('[data-update-text]')).toContainText('Version 0.8.1 verfügbar');
  await expect(updates(page).locator('[data-update-text]')).toContainText('Veröffentlicht am 28.11.2026');
  const neuigkeit = updates(page).locator('[data-update-neuigkeit]');
  await expect(neuigkeit.locator('h3')).toHaveText('Neu in Version 0.8.1 · Kleinigkeiten');
  await expect(neuigkeit.locator('li')).toHaveCount(3);
  // Zugeklappt bleibt der Stand sichtbar.
  await knopf.click();
  await expect(updates(page).locator('.abschnitt__kurz')).toContainText('Update auf 0.8.1 verfügbar');
  await expect(updates(page).locator('.abschnitt__status')).toHaveText('Update verfügbar');
});

test('Ohne Update keine Meldung beim Start', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=start');
  await page.locator('[data-kennzahl]').first().waitFor();
  await page.waitForTimeout(2500);
  await expect(page.locator('.meldung', { hasText: 'verfügbar' })).toHaveCount(0);
});

test('Jetzt aktualisieren: Rückfrage mit Sicherung, Abbrechen, Ausführen', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=sicherung&update=neu');
  await page.getByRole('button', { name: 'Jetzt sichern' }).waitFor();
  await nachUpdatesSuchen(page);
  await updates(page).getByRole('button', { name: 'Jetzt aktualisieren …' }).click();
  const dialog = page.locator('[data-update-dialog]');
  await expect(dialog.getByRole('heading', { name: 'Auf Version 0.8.1 aktualisieren' })).toBeVisible();
  await expect(dialog).toContainText('Vor dem Update wird die Haushaltsdatei gesichert');
  await expect(dialog.locator('.knopf--haupt')).toHaveCount(1);
  // Esc schließt ohne etwas zu tun; der Fokus kehrt zum Knopf zurück.
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  await expect(updates(page).getByRole('button', { name: 'Jetzt aktualisieren …' })).toBeFocused();
  // Mit der Tastatur öffnen und ausführen.
  await page.keyboard.press('Enter');
  await dialog.getByRole('button', { name: 'Sichern und aktualisieren' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator('.meldung', { hasText: 'Haushaltsdatei gesichert' })).toBeVisible();
});

test('Scheitert die Sicherung, wird nicht installiert und der Grund steht im Dialog', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=sicherung&update=sicherung-fehlt');
  await page.getByRole('button', { name: 'Jetzt sichern' }).waitFor();
  await nachUpdatesSuchen(page);
  await updates(page).getByRole('button', { name: 'Jetzt aktualisieren …' }).click();
  const dialog = page.locator('[data-update-dialog]');
  await dialog.getByRole('button', { name: 'Sichern und aktualisieren' }).click();
  await expect(dialog.locator('[data-update-fehler]')).toHaveText(
    /ließ sich die Haushaltsdatei nicht sichern.*Das Update wurde nicht installiert\./,
  );
  await expect(dialog).toBeVisible();
});

test('Suche fehlgeschlagen und nicht eingerichtet: ehrlich sichtbar', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=sicherung&update=fehler');
  await page.getByRole('button', { name: 'Jetzt sichern' }).waitFor();
  await nachUpdatesSuchen(page);
  await expect(updates(page).locator('[data-update-text]')).toHaveAttribute('role', 'alert');
  await expect(updates(page).locator('[data-update-text]')).toContainText('GitHub ist gerade nicht erreichbar');
  await expect(updates(page).locator('.abschnitt__status')).toHaveText('Suche fehlgeschlagen');

  await oeffne(page, 'zustand=offen&seite=sicherung&update=nicht-eingerichtet');
  await page.getByRole('button', { name: 'Jetzt sichern' }).waitFor();
  await aufklappen(page);
  await expect(updates(page).locator('[data-update-text]')).toContainText('nicht eingerichtet');
  await expect(updates(page).getByRole('button', { name: 'Nach Updates suchen' })).toHaveCount(0);
});

for (const [name, breite, schema] of [
  ['update-verfuegbar', 1440, 'light'],
  ['update-dialog-dunkel-900', 900, 'dark'],
] as const) {
  test(`Bild: ${name}`, async ({ page }) => {
    await page.setViewportSize({ width: breite, height: 900 });
    await page.emulateMedia({ colorScheme: schema });
    await oeffne(page, 'zustand=offen&seite=sicherung&update=neu');
    await page.getByRole('button', { name: 'Jetzt sichern' }).waitFor();
    await nachUpdatesSuchen(page);
    await expect(updates(page).locator('[data-update-neuigkeit]')).toBeVisible();
    const masse = await page.evaluate(() => ({
      inhalt: document.documentElement.scrollWidth,
      fenster: document.documentElement.clientWidth,
    }));
    expect(masse.inhalt, 'kein seitliches Überlaufen').toBeLessThanOrEqual(masse.fenster);
    if (name.includes('dialog')) {
      await updates(page).getByRole('button', { name: 'Jetzt aktualisieren …' }).click();
      await expect(page.locator('[data-update-dialog]')).toBeVisible();
      await expect(page.locator('[data-update-dialog]')).toHaveScreenshot(`${name}.png`);
    } else {
      // Die Meldung des Starts verschwindet nach einigen Sekunden; fürs Bild ausblenden.
      await page.addStyleTag({ content: '.meldungen { display: none !important; }' });
      await expect(updates(page)).toHaveScreenshot(`${name}.png`);
    }
  });
}
