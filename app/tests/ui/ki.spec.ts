import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffneSeite } from './hilfen';

// P5 · KI und Automatik. Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json).
// Im Browser wird nie etwas an einen KI-Anbieter gesendet.

const AUSGEDACHT = 'ausgedachtes-kennwort-nur-fuer-den-test';

async function oeffneKi(page: Page, reiter?: string) {
  await oeffneSeite(page, reiter ? `ki&reiter=${reiter}` : 'ki');
  await page.locator('[data-kennzahl="ki_kosten_monat"]').first().waitFor();
}

/** Klappt einen Abschnitt auf (Kopfzeile mit Titel), falls er zu ist. */
async function aufklappen(page: Page, titel: string) {
  const knopf = page
    .locator('.abschnitt__knopf')
    .filter({ has: page.locator('.abschnitt__titel', { hasText: new RegExp(`^${titel}$`) }) });
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
}

/** Öffnet unter Anbindungen › KI den Dialog hinter einem Knopf (z. B. „Ändern Anbieter“). */
async function kiDialog(page: Page, knopf: RegExp) {
  await page.getByRole('region', { name: 'KI', exact: true }).getByRole('button', { name: knopf }).click();
  const dialog = page.locator('dialog[open]');
  await dialog.waitFor();
  return dialog;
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

  test('ki-anbindungen', async ({ page }) => {
    await oeffneKi(page, 'anbindungen');
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('ki-anbindungen.png', { fullPage: true });
  });

  test('ki-schwaerzen', async ({ page }) => {
    await oeffneKi(page);
    await aufklappen(page, 'Bevor etwas an die KI geht');
    await page.getByRole('button', { name: 'Liste bearbeiten und ausprobieren' }).click();
    await page.locator('[data-seitenpanel]').waitFor();
    await page.mouse.move(400, 895);
    await expect(page).toHaveScreenshot('ki-schwaerzen.png');
  });
});

test('Schwellen: Voreinstellung und einzelne Aktion', async ({ page }) => {
  await oeffneKi(page);
  await expect(page.getByRole('button', { name: 'ausgewogen', exact: true })).toHaveAttribute('aria-pressed', 'true');
  const kategorie = page.getByLabel('Einstellung für Kategorie vergeben');
  const steuer = page.getByLabel('Einstellung für Betriebsausgabe (EÜR)');
  // Schritt 7: Kategorien laufen schon ab 50 % von selbst (vorsichtig 75 %).
  await expect(kategorie).toHaveValue('automatisch:50');
  await expect(page.getByLabel('Einstellung für Dokumentart erkennen')).toHaveValue('automatisch:90');
  await expect(steuer).toHaveValue('automatisch:95');
  await expect(page.getByLabel('Einstellung für Nebenkostenabrechnung bewerten')).toHaveValue('fragen');

  await page.getByRole('button', { name: 'vorsichtig', exact: true }).click();
  await expect(kategorie).toHaveValue('automatisch:75');
  await expect(page.getByLabel('Einstellung für Dokumentart erkennen')).toHaveValue('automatisch:97');
  await expect(steuer).toHaveValue('fragen');

  // Eine Aktion abweichend einstellen: Dann gilt keine Voreinstellung mehr als gewählt.
  await kategorie.selectOption('aus');
  await expect(kategorie).toHaveValue('aus');
  await expect(page.getByRole('button', { name: 'vorsichtig', exact: true })).toHaveAttribute('aria-pressed', 'false');

  // Statistik des Beispielhaushalts steht in der Zeile.
  const zeile = page.locator('tr[data-aktion="kategorie"]');
  await expect(zeile).toContainText('412');
  await expect(zeile).toContainText('37');
});

test('Schwärzen: Probe zeigt Platzhalter, Nachprüfung warnt bei anderer Schreibweise', async ({ page }) => {
  await oeffneKi(page);
  await aufklappen(page, 'Bevor etwas an die KI geht');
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
  // Alte Adresse führt zu Anbindungen, Abschnitt KI offen.
  await expect(page.getByRole('heading', { level: 1, name: 'Anbindungen' })).toBeVisible();
  await expect(page.locator('[data-ki-zustand]')).toHaveText('aus');
  await expect(page.locator('[data-ki-schluessel]')).toHaveText('nicht eingetragen');

  // Schlüssel im Dialog: Feld verdeckt, danach nur „eingetragen“.
  let dialog = await kiDialog(page, /^Eintragen Schlüssel/);
  const feld = dialog.getByLabel('Schlüssel', { exact: true });
  await expect(feld).toHaveAttribute('type', 'password');
  await feld.fill(AUSGEDACHT);
  await dialog.locator('.knopf--haupt').click();
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  await expect(page.locator('[data-ki-schluessel]')).toHaveText('eingetragen');
  expect(await page.content()).not.toContain(AUSGEDACHT);

  dialog = await kiDialog(page, /^Ändern Anbieter/);
  await dialog.getByLabel('Modell').fill('beispielmodell');
  await dialog.getByRole('button', { name: 'Speichern' }).click();
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  await expect(page.locator('[data-ki-anbieter]')).toContainText('Modell: beispielmodell');
  await page.getByLabel('KI verwenden').selectOption('ja');
  await expect(page.locator('[data-ki-zustand]')).toHaveText('bereit');

  // Eine unverschlüsselte fremde Adresse wird abgelehnt – der Satz steht im Dialog.
  dialog = await kiDialog(page, /^Ändern Anbieter/);
  await dialog.getByLabel('Adresse des Anbieters').fill('http://fremd.example/v1');
  await dialog.getByRole('button', { name: 'Speichern' }).click();
  await expect(dialog.getByRole('alert')).toContainText('https://');
  await page.keyboard.press('Escape');
  await expect(page.locator('dialog[open]')).toHaveCount(0);

  // In der Vorschau wird nichts gesendet.
  await page.getByRole('button', { name: 'Verbindung testen' }).click();
  await expect(page.locator('[data-ki-test]')).toContainText('nichts gesendet');
  // „Kategorien vergeben“ steht unter KI und Automatik › Mit der KI vorbereiten; die Schätzung sagt
  // ehrlich, dass die Vorschau einen Lauf nur nachspielt.
  await page
    .getByRole('navigation', { name: 'Bereiche' })
    .getByRole('button', { name: 'KI und Automatik', exact: true })
    .click();
  await aufklappen(page, 'Mit der KI vorbereiten');
  await expect(page.locator('[data-ki-schaetzung]')).toContainText('Vorschau: nachgespielter Lauf');
});

test('Kosten des Monats: überall dieselbe Zahl, mit Rechenweg', async ({ page }) => {
  await oeffneKi(page, 'anbindung-und-kosten');
  const kosten = (await kennzahlen(page))['ki_kosten_monat'] ?? [];
  expect(kosten.length).toBeGreaterThanOrEqual(3);
  expect(new Set(kosten).size).toBe(1);
  expect(kosten[0]).toBe('2,14 €');
  await expect(page.getByLabel('Budget und Verbrauch')).toContainText('von 8,00 € Monatsbudget');
  const dialog = await kiDialog(page, /^Ändern Monatsbudget/);
  await expect(dialog.getByLabel('Monatsbudget')).toHaveValue('8,00 €');
  await page.keyboard.press('Escape');
  // Auf KI und Automatik steht dieselbe Zahl oben in der Zeile.
  await oeffneKi(page);
  expect((await kennzahlen(page))['ki_kosten_monat']).toEqual(['2,14 €']);
});

test('Protokoll zeigt Aufträge ohne Inhalte', async ({ page }) => {
  // Alte Adresse „protokoll“: KI und Automatik, Schritte und Protokoll aufgeklappt.
  await oeffneKi(page, 'protokoll');
  await expect(page.getByRole('heading', { level: 1, name: 'KI und Automatik' })).toBeVisible();
  const tabelle = page.locator('table.ki-protokoll');
  await expect(tabelle.locator('tbody tr').first()).toContainText('Kategorie vergeben');
  await expect(tabelle).toContainText('Nicht gesendet');
  await expect(tabelle).toContainText('13,68 ct');
  await expect(page.getByText('Hier stehen nie Belegtexte, Namen oder Schlüssel')).toBeVisible();
});

test('Nur ansehen: nichts lässt sich ändern', async ({ page }) => {
  await oeffneSeite(page, 'ki&nurlesen=1');
  await aufklappen(page, 'Bevor etwas an die KI geht');
  await expect(page.getByLabel('Einstellung für Kategorie vergeben')).toBeDisabled();
  await expect(page.getByRole('button', { name: 'mutig', exact: true })).toBeDisabled();
  await expect(page.getByRole('radio', { name: /Anhalten/ })).toBeDisabled();
});

test('Dunkel und schmal: alle Reiter ohne seitliches Überlaufen', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.setViewportSize({ width: 900, height: 900 });
  for (const reiter of ['automatik-und-datenschutz', 'anbindungen', 'protokoll', 'paperless', 'ordner', 'bank']) {
    await oeffneKi(page, reiter);
    await ohneUeberlauf(page, reiter);
  }
});

test('S5: alle Aktionen angeschlossen; „Offenes vorbereiten“ ehrlich bei ausgeschalteter KI', async ({ page }) => {
  await oeffneKi(page);
  // Zugeklappt sagt die Kurzzeile schon, was offen ist und dass die KI aus ist.
  await expect(page.getByRole('region', { name: 'Mit der KI vorbereiten' })).toContainText('Die KI ist aus');
  await aufklappen(page, 'Mit der KI vorbereiten');
  await expect(page.getByText('noch ohne Wirkung – folgt')).toHaveCount(0);
  await expect(page.locator('[data-aktion]')).toHaveCount(10);
  const karte = page.getByRole('region', { name: 'Offenes mit der KI vorbereiten' });
  await expect(karte.locator('[data-ki-vorbereiten]')).toContainText('1 Nebenkostenabrechnung mit unbekannten Posten');
  await expect(karte.locator('[data-ki-vorbereiten]')).toContainText('Die KI ist aus');
  await expect(karte.getByRole('button', { name: 'Jetzt vorbereiten' })).toBeDisabled();
});

// ═══════════════════════ T3 · KI erklärt, Rückgängig ═══════════════════════

/** Schaltet die KI in der Vorschau ein (es wird trotzdem nie etwas gesendet). */
async function kiEinschalten(page: Page) {
  await oeffneKi(page, 'anbindungen');
  let dialog = await kiDialog(page, /^Eintragen Schlüssel/);
  await dialog.getByLabel('Schlüssel', { exact: true }).fill(AUSGEDACHT);
  await dialog.locator('.knopf--haupt').click();
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  dialog = await kiDialog(page, /^Ändern Anbieter/);
  await dialog.getByLabel('Modell').fill('beispielmodell');
  await dialog.getByRole('button', { name: 'Speichern' }).click();
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  await page.getByLabel('KI verwenden').selectOption('ja');
  await expect(page.locator('[data-ki-zustand]')).toHaveText('bereit');
}

test.describe('Bildvergleich T3', () => {
  test('ki-protokoll-schritte', async ({ page }) => {
    await oeffneKi(page, 'protokoll');
    const karte = page.locator('[data-ki-schritte]');
    await expect(karte).toContainText('Automatische Schritte');
    await page.mouse.move(700, 5);
    await expect(karte).toHaveScreenshot('ki-protokoll-schritte.png');
  });

  test('ki-erklaeren', async ({ page }) => {
    await kiEinschalten(page);
    const karte = page.getByRole('region', { name: 'Budget und Verbrauch' });
    await karte.getByRole('button', { name: 'Erklären' }).click();
    await expect(karte.locator('[data-ki-erklaerung]')).toContainText('2,14 €');
    await page.mouse.move(700, 5);
    await expect(karte).toHaveScreenshot('ki-erklaeren.png');
  });

  test('ki-zeitraum', async ({ page }) => {
    await kiEinschalten(page);
    await page
      .getByRole('navigation', { name: 'Bereiche' })
      .getByRole('button', { name: 'KI und Automatik', exact: true })
      .click();
    await aufklappen(page, 'Mit der KI vorbereiten');
    const karte = page.locator('[data-ki-zeitraum]');
    await expect(karte.locator('[data-ki-schaetzung]')).toContainText('Geschätzte Kosten');
    await page.mouse.move(700, 5);
    await expect(karte).toHaveScreenshot('ki-zeitraum.png');
  });
});

test('T3: Ohne KI gibt es keinen Knopf „Erklären“ – der Rechenweg bleibt wie bisher', async ({ page }) => {
  await oeffneKi(page, 'anbindungen');
  await expect(page.locator('ul.rechenweg').first()).toBeVisible();
  await expect(page.locator('[data-ki-erklaeren]')).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Erklären' })).toHaveCount(0);
});

test('T3: Erklären am Rechenweg – nachgespielte Antwort nennt nur Zahlen aus dem Rechenweg', async ({ page }) => {
  await kiEinschalten(page);
  const karte = page.getByRole('region', { name: 'Budget und Verbrauch' });
  const zeilen = await karte.locator('ul.rechenweg li').allTextContents();
  await karte.getByRole('button', { name: 'Erklären' }).click();
  const text = (await karte.locator('[data-ki-erklaerung] p').first().textContent()) ?? '';
  for (const zahl of text.match(/[\d.,]*\d/g) ?? []) {
    expect(
      zeilen.some((z) => z.includes(zahl)),
      `„${zahl}“ steht im Rechenweg`,
    ).toBe(true);
  }
  await expect(karte.locator('[data-ki-erklaerung]')).toContainText('nachgespielte Antwort');
  // Ausschalten: der Knopf verschwindet überall.
  await page.getByLabel('KI verwenden').selectOption('nein');
  await expect(page.locator('[data-ki-erklaeren]')).toHaveCount(0);
});

test('T3: Protokoll – Zurücknehmen mit Rückfrage in der Mitte, Gründe, Korrektur im Seitenpanel', async ({ page }) => {
  await oeffneKi(page, 'protokoll');
  const karte = page.locator('[data-ki-schritte]');
  // Regel, KI und Automatik stehen mit „Wer“ in der Liste; Zurückgenommenes bleibt sichtbar.
  await expect(karte).toContainText('Regel „Tankstelle Nord“');
  await expect(karte).toContainText('Automatik');
  await expect(karte).toContainText('zurückgenommen');
  // Wo es nicht geht, steht der Grund.
  const art = karte.locator('tr', { hasText: 'Dokumentart „Garantieschein“' });
  await expect(art).toContainText('lässt sich nicht weglassen');

  const zeile = karte.locator('tr', { hasText: 'Regel „Tankstelle Nord“' }).first();
  await zeile.getByRole('button', { name: 'Zurücknehmen' }).click();
  const frage = page.locator('dialog[open]');
  await expect(frage).toContainText('nicht noch einmal von selbst');
  await frage.getByRole('button', { name: 'Zurücknehmen' }).click();
  await expect(page.locator('[data-ki-schritt-meldung]')).toContainText('zurückgenommen');

  // Korrektur der Dokumentart im Seitenpanel; die Liste bleibt sichtbar.
  await art.getByRole('button', { name: 'Angaben korrigieren' }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByLabel('Dokumentart')).toHaveValue('garantieschein');
  await expect(panel).toContainText('Schritte der neuen Art laufen neu');
  await expect(karte).toBeVisible();
  await panel.getByLabel('Dokumentart').selectOption('rechnung');
  await panel.getByRole('button', { name: 'Korrektur speichern' }).click();
  await expect(page.locator('[data-seitenpanel]')).toHaveCount(0);
  await expect(page.locator('[data-ki-schritt-meldung]')).toContainText('abhängigen Schritte');
});

test('T3: Zeitraum kategorisieren – Schätzung vorher, ehrlich bei ausgeschalteter KI', async ({ page }) => {
  await oeffneKi(page);
  await aufklappen(page, 'Mit der KI vorbereiten');
  const karte = page.locator('[data-ki-zeitraum]');
  await expect(karte.locator('[data-ki-schaetzung]')).toContainText('Die KI ist aus');
  await expect(karte.getByRole('button', { name: 'Jetzt kategorisieren' })).toBeDisabled();
  await expect(karte.getByLabel('Auch Buchungen mit unbestätigtem Vorschlag')).toBeChecked();
});

test('T3: Dunkel und schmal – Protokoll und Panel ohne seitliches Überlaufen', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.setViewportSize({ width: 900, height: 900 });
  await oeffneKi(page, 'protokoll');
  await ohneUeberlauf(page, 'Protokoll');
  await page
    .locator('[data-ki-schritte] tr', { hasText: 'Dokumentart' })
    .getByRole('button', { name: 'Angaben korrigieren' })
    .click();
  await ohneUeberlauf(page, 'Korrektur');
});

// ═══════════════════════ Schritt 7 · K KI-Kategorisierung und Fortschritt ═══════════════════════

/** Schaltet in der Vorschau ein lokales Modell ein (ohne Schlüssel); `tempo` steuert den nachgespielten Lauf. */
async function lokalEinschalten(page: Page, tempo: 'schnell' | 'halt' | 'normal' = 'schnell') {
  await oeffneKi(page, `anbindungen&tempo=${tempo}`);
  const dialog = await kiDialog(page, /^Ändern Anbieter/);
  await dialog.getByLabel('Art').selectOption('lokal');
  await expect(dialog.getByLabel('Adresse des Anbieters')).toHaveValue('http://localhost:11434/v1');
  await expect(dialog.locator('[data-ki-lokal-hinweis]')).toContainText('OLLAMA_HOST=0.0.0.0');
  await dialog.getByLabel('Adresse des Anbieters').fill('http://192.168.178.20:11434/v1');
  await dialog.getByLabel('Modell').fill('deepseek-r1:14b');
  await dialog.getByRole('button', { name: 'Speichern' }).click();
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  await page.getByLabel('KI verwenden').selectOption('ja');
  await expect(page.locator('[data-ki-zustand]')).toHaveText('bereit');
}

async function zuKategorienVergeben(page: Page) {
  // Schmales Fenster: die Seitenleiste liegt hinter ☰.
  const menue = page.getByRole('button', { name: 'Menü ausklappen' });
  if (await menue.isVisible()) await menue.click();
  await page
    .getByRole('navigation', { name: 'Bereiche' })
    .getByRole('button', { name: 'KI und Automatik', exact: true })
    .click();
  await aufklappen(page, 'Mit der KI vorbereiten');
  await page.locator('[data-ki-zeitraum]').scrollIntoViewIfNeeded();
}

test('K: lokales Modell im Heimnetz – ohne Schlüssel, ohne Kosten', async ({ page }) => {
  await lokalEinschalten(page);
  const ki = page.getByRole('region', { name: 'KI', exact: true });
  await expect(page.locator('[data-ki-anbieter]')).toContainText('http://192.168.178.20:11434/v1');
  await expect(page.locator('[data-ki-art]')).toContainText('Lokales Modell');
  await expect(page.locator('[data-ki-schluessel]')).toHaveText('nicht nötig (lokales Modell)');
  // Preis 0: keine Kosten, kein Budget, kein Verbrauch.
  await expect(ki.locator('[data-ki-kostenlos]')).toHaveText('keine Kosten');
  await expect(page.getByRole('region', { name: 'Budget und Verbrauch' })).toHaveCount(0);
  // Eine Adresse im Internet ohne Verschlüsselung bleibt verboten.
  const dialog = await kiDialog(page, /^Ändern Anbieter/);
  await dialog.getByLabel('Adresse des Anbieters').fill('http://fremd.example/v1');
  await dialog.getByRole('button', { name: 'Speichern' }).click();
  await expect(dialog.getByRole('alert')).toContainText('im eigenen Netz');
  await page.keyboard.press('Escape');
  // Die Schätzung nennt keine Kosten.
  await zuKategorienVergeben(page);
  await expect(page.locator('[data-ki-schaetzung]')).toContainText('Ein lokales Modell kostet nichts.');
  await expect(page.locator('[data-ki-schaetzung]')).not.toContainText('Geschätzte Kosten');
  await expect(page.locator('[data-ki-kostenlos]')).toHaveText('Lokales Modell – keine Kosten');
});

test('K: Statusanzeige zeigt Schritt, Wartezeit und Balken; die Seiten bleiben benutzbar; Abbrechen', async ({ page }) => {
  await lokalEinschalten(page, 'halt');
  await zuKategorienVergeben(page);
  await page.getByRole('button', { name: 'Jetzt kategorisieren' }).click();
  const status = page.locator('[data-ki-status]');
  await expect(status).toContainText('Kategorien vergeben');
  await expect(status.locator('[data-ki-status-schritt]')).toHaveText('Auftrag 1 von 3 · 3 Gegenparteien');
  await expect(status.locator('[data-ki-status-warten]')).toHaveText('Das Modell antwortet seit 2 s');
  await expect(status.getByRole('progressbar', { name: 'Fortschritt' })).toHaveAttribute('aria-valuetext', '0 von 3');
  await expect(page.getByRole('button', { name: 'Jetzt kategorisieren' })).toBeDisabled();
  await expect(page.locator('[data-ki-lauf]')).toContainText('unten rechts');
  await page.mouse.move(700, 5);
  await expect(status).toHaveScreenshot('ki-status.png');

  // Während die KI arbeitet, lädt eine andere Seite ganz normal; die Anzeige bleibt.
  await page.getByRole('navigation', { name: 'Bereiche' }).getByRole('button', { name: /^Start/ }).click();
  await page.locator('[data-kennzahl]').first().waitFor();
  await expect(status).toBeVisible();

  // Abbrechen: nach dem laufenden Schritt; danach eine Meldung.
  await status.getByRole('button', { name: 'Abbrechen' }).click();
  await expect(status).toHaveCount(0);
  await expect(page.locator('.meldung').last()).toContainText('Abgebrochen');
});

test('K: ganzer Lauf – Ergebnis als Meldung, Rückfrage im Dialog, neue Kategorie zurücknehmbar', async ({ page }) => {
  await lokalEinschalten(page, 'schnell');
  await zuKategorienVergeben(page);
  await page.getByRole('button', { name: 'Jetzt kategorisieren' }).click();
  // Am Ende: Meldung mit dem Ergebnis aus dem Kern (warum etwas offen bleibt) und der Rückfragen-Dialog.
  const dialog = page.locator('dialog[open][data-ki-rueckfragen]');
  await expect(dialog).toBeVisible({ timeout: 15_000 });
  const meldung = page.locator('.meldung').filter({ hasText: 'am Händler erkannt' });
  await expect(meldung).toContainText('3 Buchungen am Händler erkannt (ohne KI).');
  await expect(meldung).toContainText('1 Buchung wartet auf Ihre Antwort (1 Rückfrage)');
  // Für das Bild: warten, bis die Meldung von selbst verschwindet (das Ergebnis bleibt im Abschnitt).
  await page.mouse.move(700, 5);
  await expect(meldung).toHaveCount(0, { timeout: 12_000 });
  await expect(dialog).toContainText('Die KI hat 1 Rückfrage');
  await expect(dialog).toContainText('Max Beispielmann');
  await expect(dialog).toContainText('Wofür zahlen Sie an „Max Beispielmann“?');
  await expect(dialog.locator('.knopf--haupt')).toHaveCount(1);
  await page.mouse.move(700, 5);
  await expect(dialog).toHaveScreenshot('ki-rueckfragen.png');
  await dialog.getByRole('button', { name: 'Sonstiges › Geschenke' }).click();
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  await expect(page.locator('.meldung').last()).toContainText('„Max Beispielmann“ → Sonstiges › Geschenke');
  // Von der KI angelegte Kategorie: gekennzeichnet und zurücknehmbar.
  const neu = page.locator('[data-ki-neue-kategorien]');
  await expect(neu).toContainText('Haushalt › Haustiere');
  await expect(neu).toContainText('von der KI angelegt');
  await neu.getByRole('button', { name: /Zurücknehmen/ }).click();
  await expect(neu).toHaveCount(0);
  await expect(page.locator('.meldung').last()).toContainText('ist entfernt');
  // Das Ergebnis des Laufs bleibt im Abschnitt stehen.
  await expect(page.locator('[data-ki-ergebnis]')).toContainText('Neu angelegt von der KI');
});

test('K: Rückfragen aus „Zu erledigen“ öffnen den Dialog; leer ehrlich', async ({ page }) => {
  await oeffneSeite(page, 'ki&reiter=rueckfragen');
  const dialog = page.locator('dialog[open][data-ki-rueckfragen]');
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText('Keine Rückfragen der KI');
  await expect(dialog).toContainText('Die KI hat gerade keine Rückfragen.');
  await page.keyboard.press('Escape');
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  await expect(page.getByRole('heading', { level: 1, name: 'KI und Automatik' })).toBeVisible();
});

test('K: dunkel und 900 px – Statusanzeige und Rückfragen ohne seitliches Überlaufen', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.setViewportSize({ width: 900, height: 900 });
  await lokalEinschalten(page, 'halt');
  await zuKategorienVergeben(page);
  await page.getByRole('button', { name: 'Jetzt kategorisieren' }).click();
  const status = page.locator('[data-ki-status]');
  await expect(status.locator('[data-ki-status-warten]')).toHaveText('Das Modell antwortet seit 2 s');
  await ohneUeberlauf(page, 'Statusanzeige');
  await page.mouse.move(450, 5);
  await expect(status).toHaveScreenshot('ki-status-dunkel.png');
  // Mit der Tastatur erreichbar.
  await status.getByRole('button', { name: 'Abbrechen' }).focus();
  await page.keyboard.press('Enter');
  await expect(status).toHaveCount(0);
});

test('Review 3: KI-Kasten ohne Widersprüche – Zählzeile, Schätzung, Einstellung und Vorbereiten aus derselben Kopie', async ({ page }) => {
  await lokalEinschalten(page, 'halt');
  await zuKategorienVergeben(page);
  const zeitraum = page.locator('[data-ki-zeitraum]');
  const schaetzung = page.locator('[data-ki-schaetzung]');
  await expect(schaetzung).toContainText('je höchstens 3 Gegenparteien');
  // Die Einstellung darunter nennt dieselbe Zahl.
  await expect(zeitraum).toContainText('3 Gegenparteien');
  await expect(zeitraum).not.toContainText('25 Gegenparteien');
  // Die Zählzeile kommt aus derselben Kopie wie die Schätzung (13 = 12 + 1, eine bleibt außen vor).
  await expect(zeitraum).toContainText('13 Buchungen ohne Kategorie.');
  await expect(zeitraum).not.toContainText('1 Buchung ohne Kategorie.');
  // „Offenes vorbereiten“ sagt nicht mehr „Die KI ist aus“, der Knopf ist bedienbar.
  const vorbereiten = page.locator('[data-ki-vorbereiten]');
  await expect(vorbereiten).not.toContainText('Die KI ist aus');
  await expect(page.getByRole('button', { name: 'Jetzt vorbereiten' })).toBeEnabled();
  await page.screenshot({ path: 'test-results/review3-ki-kasten.png', fullPage: false });
});
