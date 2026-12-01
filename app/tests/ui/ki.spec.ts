import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffneSeite } from './hilfen';

// P5 · KI und Automatik. Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json).
// Im Browser wird nie etwas an einen KI-Anbieter gesendet.

const AUSGEDACHT = 'ausgedachtes-kennwort-nur-fuer-den-test';

async function oeffneKi(page: Page, reiter?: string) {
  await oeffneSeite(page, reiter ? `ki&reiter=${reiter}` : 'ki');
  await page.locator('[data-kennzahl="ki_kosten_monat"]').first().waitFor();
}

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

test.describe('Bildvergleich KI und Automatik', () => {
  test('ki', async ({ page }) => {
    await oeffneKi(page);
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('ki.png', { fullPage: true });
  });

  test('ki-schwaerzen', async ({ page }) => {
    await oeffneKi(page);
    await page.getByRole('button', { name: 'Liste bearbeiten und ausprobieren' }).click();
    await page.locator('[data-seitenpanel]').waitFor();
    await page.mouse.move(400, 895);
    await expect(page).toHaveScreenshot('ki-schwaerzen.png');
  });
});

test('Schwellen: Voreinstellung und einzelne Aktion', async ({ page }) => {
  await oeffneKi(page);
  await expect(page.getByRole('button', { name: 'ausgewogen' })).toHaveAttribute('aria-pressed', 'true');
  const kategorie = page.getByLabel('Einstellung für Kategorie vergeben');
  const steuer = page.getByLabel('Einstellung für Betriebsausgabe (EÜR)');
  await expect(kategorie).toHaveValue('automatisch:90');
  await expect(steuer).toHaveValue('automatisch:95');
  await expect(page.getByLabel('Einstellung für Nebenkostenabrechnung bewerten')).toHaveValue('fragen');

  await page.getByRole('button', { name: 'vorsichtig' }).click();
  await expect(kategorie).toHaveValue('automatisch:97');
  await expect(steuer).toHaveValue('fragen');

  // Eine Aktion abweichend einstellen: Dann gilt keine Voreinstellung mehr als gewählt.
  await kategorie.selectOption('aus');
  await expect(kategorie).toHaveValue('aus');
  await expect(page.getByRole('button', { name: 'vorsichtig' })).toHaveAttribute('aria-pressed', 'false');

  // Statistik des Beispielhaushalts steht in der Zeile.
  const zeile = page.locator('tr[data-aktion="kategorie"]');
  await expect(zeile).toContainText('412');
  await expect(zeile).toContainText('37');
});

test('Schwärzen: Probe zeigt Platzhalter, Nachprüfung warnt bei anderer Schreibweise', async ({ page }) => {
  await oeffneKi(page);
  await page.getByRole('button', { name: 'Liste bearbeiten und ausprobieren' }).click();
  const probe = page.getByLabel('So würde gesendet', { exact: true });
  await expect(probe).toContainText('[Person 1]');
  await expect(probe).toContainText('[IBAN 1]');
  await expect(probe).not.toContainText('Tom');
  await expect(probe).toHaveAttribute('data-probe', 'sicher');

  await page.getByLabel('Beispieltext').fill('Abbuchung von DE00.2505.0180.0000.1111.01');
  await page.getByRole('button', { name: 'So würde gesendet' }).click();
  await expect(probe).toHaveAttribute('data-probe', 'unsicher');
  await expect(page.getByText('Achtung: Die Nachprüfung findet noch eigene Angaben')).toBeVisible();

  // Was dann geschieht, ist einstellbar; Standard ist Anhalten.
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-seitenpanel]')).toHaveCount(0);
  await expect(page.getByRole('radio', { name: /Anhalten/ })).toBeChecked();
  await page.getByRole('radio', { name: /Nicht verarbeiten/ }).click(); // gesetzt wird erst nach der Antwort des Kerns – darum click statt check
  await expect(page.getByRole('radio', { name: /Nicht verarbeiten/ })).toBeChecked();
});

test('Anbindung: Der Schlüssel wird eingetragen, aber nie angezeigt', async ({ page }) => {
  await oeffneKi(page, 'anbindung-und-kosten');
  await expect(page.locator('[data-ki-zustand]')).toHaveText('aus');
  await expect(page.locator('[data-ki-schluessel]')).toHaveText('nicht eingetragen');

  const feld = page.getByLabel('Schlüssel', { exact: true });
  await expect(feld).toHaveAttribute('type', 'password');
  await feld.fill(AUSGEDACHT);
  await page.getByRole('button', { name: 'Eintragen' }).click();
  await expect(page.locator('[data-ki-schluessel]')).toHaveText('eingetragen');
  await expect(feld).toHaveValue('');
  expect(await page.content()).not.toContain(AUSGEDACHT);

  await page.getByLabel('Modell').fill('beispielmodell');
  await page.getByRole('button', { name: 'Speichern' }).first().click();
  await page.getByLabel('KI verwenden').selectOption('ja');
  await expect(page.locator('[data-ki-zustand]')).toHaveText('bereit');

  // Eine unverschlüsselte fremde Adresse wird abgelehnt.
  await page.getByLabel('Adresse des Anbieters').fill('http://fremd.example/v1');
  await page.getByRole('button', { name: 'Speichern' }).first().click();
  await expect(page.getByRole('alert')).toContainText('https://');

  // In der Vorschau wird nichts gesendet.
  await page.getByRole('button', { name: 'Verbindung testen' }).click();
  await expect(page.locator('[data-ki-test]')).toContainText('nichts gesendet');
  await page.getByRole('button', { name: 'Jetzt Buchungen ohne Kategorie vorschlagen lassen' }).click();
  await expect(page.locator('[data-ki-lauf]')).toContainText('nichts gesendet');
});

test('Kosten des Monats: überall dieselbe Zahl, mit Rechenweg', async ({ page }) => {
  await oeffneKi(page, 'anbindung-und-kosten');
  const kosten = (await kennzahlen(page))['ki_kosten_monat'] ?? [];
  expect(kosten.length).toBeGreaterThanOrEqual(3);
  expect(new Set(kosten).size).toBe(1);
  expect(kosten[0]).toBe('2,14 €');
  await expect(page.getByLabel('Budget und Verbrauch')).toContainText('von 8,00 € Monatsbudget');
  await expect(page.getByLabel('Monatsbudget')).toHaveValue('8,00 €');
});

test('Protokoll zeigt Aufträge ohne Inhalte', async ({ page }) => {
  await oeffneKi(page, 'protokoll');
  const tabelle = page.locator('table.ki-protokoll');
  await expect(tabelle.locator('tbody tr').first()).toContainText('Kategorie vergeben');
  await expect(tabelle).toContainText('Nicht gesendet');
  await expect(tabelle).toContainText('13,68 ct');
  await expect(page.getByText('Hier stehen nie Belegtexte, Namen oder Schlüssel')).toBeVisible();
});

test('Nur ansehen: nichts lässt sich ändern', async ({ page }) => {
  await oeffneSeite(page, 'ki&nurlesen=1');
  await expect(page.getByLabel('Einstellung für Kategorie vergeben')).toBeDisabled();
  await expect(page.getByRole('button', { name: 'mutig' })).toBeDisabled();
  await expect(page.getByRole('radio', { name: /Anhalten/ })).toBeDisabled();
});

test('Dunkel und schmal: alle Reiter ohne seitliches Überlaufen', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.setViewportSize({ width: 900, height: 900 });
  for (const reiter of ['automatik-und-datenschutz', 'anbindung-und-kosten', 'protokoll']) {
    await oeffneKi(page, reiter);
    await ohneUeberlauf(page, reiter);
  }
});

test('S5: alle Aktionen angeschlossen; „Offenes vorbereiten“ ehrlich bei ausgeschalteter KI', async ({ page }) => {
  await oeffneKi(page);
  await expect(page.getByText('noch ohne Wirkung – folgt')).toHaveCount(0);
  await expect(page.locator('[data-aktion]')).toHaveCount(9);
  const karte = page.getByRole('region', { name: 'Offenes mit der KI vorbereiten' });
  await expect(karte.locator('[data-ki-vorbereiten]')).toContainText('1 Nebenkostenabrechnung mit unbekannten Posten');
  await expect(karte.locator('[data-ki-vorbereiten]')).toContainText('Die KI ist aus');
  await expect(karte.getByRole('button', { name: 'Jetzt vorbereiten' })).toBeDisabled();
});
