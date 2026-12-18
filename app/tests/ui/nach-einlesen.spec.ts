import { expect, test, type Page } from '@playwright/test';
import { gruppeOeffnen, oeffne } from './hilfen';

// Schritt 8 · E: Die KI arbeitet nach dem Einlesen selbstständig. Der Kern hat an einer Kopie des
// Beispielhaushalts einen erfundenen Auszug eingelesen und den Lauf mit einer Attrappe aufgezeichnet
// (vorschau_daten/nach_einlesen.rs); die Vorschau spielt ihn nach „Dateien wählen“ ab.
// Im Browser wird nie etwas an einen KI-Anbieter gesendet.

async function eingang(page: Page, szenario: string, tempo: 'schnell' | 'halt' = 'schnell') {
  await oeffne(page, `zustand=offen&seite=eingang&szenario=${szenario}&tempo=${tempo}`);
  await page.getByRole('button', { name: 'Dateien wählen' }).waitFor();
}

async function zuKi(page: Page) {
  const menue = page.getByRole('button', { name: 'Menü ausklappen' });
  if (await menue.isVisible()) await menue.click();
  await gruppeOeffnen(page, 'system');
  await page
    .getByRole('navigation', { name: 'Bereiche' })
    .getByRole('button', { name: 'KI und Automatik', exact: true })
    .click();
  const abschnitt = page.locator('[data-nach-einlesen]');
  await abschnitt.waitFor();
  const knopf = abschnitt.locator('.abschnitt__knopf');
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
  return abschnitt;
}

/** Schließt die Meldung „Im Eingang“ (sie liegt sonst unten rechts über dem Bild). */
async function eingangsmeldungSchliessen(page: Page) {
  const meldung = page.locator('[data-eingangsmeldung]');
  if (await meldung.isVisible()) await meldung.getByRole('button', { name: 'Schließen' }).click();
}

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

test('Auszug einlesen: Der Lauf startet von selbst, die Statusanzeige zeigt ihn, Abbrechen geht', async ({ page }) => {
  await eingang(page, 'einlesen', 'halt');
  await page.getByRole('button', { name: 'Dateien wählen' }).click();
  await expect(page.locator('[data-eingangsmeldung]')).toContainText('Vorschau:');
  const status = page.locator('[data-ki-status]');
  await expect(status).toContainText('Neue Buchungen einordnen');
  await expect(status.locator('[data-ki-status-schritt]')).toHaveText('Kategorien · Auftrag 1 von 2 · 3 Gegenparteien');
  await expect(status.locator('[data-ki-status-warten]')).toHaveText('Das Modell antwortet seit 2 s');
  await expect(status.getByRole('progressbar', { name: 'Fortschritt' })).toHaveAttribute('aria-valuetext', '0 von 2');
  await page.mouse.move(700, 5);
  await expect(status).toHaveScreenshot('nach-einlesen-status.png');
  // Die Seiten bleiben benutzbar, während die KI arbeitet.
  await page.getByRole('navigation', { name: 'Bereiche' }).getByRole('button', { name: /^Start/ }).click();
  await page.locator('[data-kennzahl]').first().waitFor();
  await expect(status).toBeVisible();
  await status.getByRole('button', { name: 'Abbrechen' }).click();
  await expect(status).toHaveCount(0);
  await expect(page.locator('.meldung').last()).toContainText('Abgebrochen');
});

test('Auszug einlesen: Ergebnis als Meldung mit Sprung zu den Zuordnungen der KI; letzter Lauf unter KI und Automatik', async ({ page }) => {
  await eingang(page, 'einlesen');
  await page.getByRole('button', { name: 'Dateien wählen' }).click();
  const meldung = page.locator('.meldung').filter({ hasText: '9 neue Buchungen eingelesen' });
  await expect(meldung).toBeVisible({ timeout: 15_000 });
  await expect(meldung).toContainText(
    '4 von der KI zugeordnet, 1 Vorschlag zum Bestätigen, 1 Rückfrage in „Zu erledigen“, 1 Vertragsvorschlag eingeordnet.',
  );
  // Kein Dialog von selbst: Rückfragen stehen in „Zu erledigen“.
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  await page.mouse.move(1100, 700);
  // Kleines Bild: wenige abweichend geglättete Schriftpixel auf dem Prüfrechner sind schon 1 %.
  await expect(meldung).toHaveScreenshot('nach-einlesen-meldung.png', { maxDiffPixelRatio: 0.02 });
  await meldung.getByRole('button', { name: '5 Zuordnungen der KI ansehen →' }).click();
  // Geld › Buchungen, gefiltert auf „von der KI“ im November.
  await expect(page.getByRole('heading', { level: 1, name: 'Buchungen' })).toBeVisible();
  await expect(page).toHaveURL(/reiter=buchungen/);
  await expect(page).toHaveURL(/herkunft=ki/);
  await expect(page.locator('[data-filter-herkunft]')).toHaveValue('ki');
  await expect(page.locator('[data-herkunft-hinweis]')).toBeVisible();
  // (Die Vorschau zeigt den Beispielhaushalt – dort sind es die drei Zuordnungen der KI aus dem November.)
  await expect(page.locator('[data-buchung-zeile] [data-herkunft="ki"]')).toHaveCount(3);

  // Der nächste Sprung nimmt den Filter nicht mit.
  const abschnitt = await zuKi(page);
  await expect(page).not.toHaveURL(/herkunft=ki/);
  await expect(abschnitt.locator('[data-nach-einlesen-status]')).toHaveText('automatisch (kostenloses Modell)');
  // Dort steht der ganze Satz aus dem Kern.
  await expect(abschnitt.locator('[data-nach-einlesen-letzter]')).toContainText(
    'Zuletzt am 30.11.2026: Nach dem Einlesen (9 neue Buchungen): Die KI hat 6 Buchungen angesehen: 4 automatisch zugeordnet, 1 als Vorschlag, 1 mit Rückfrage.',
  );
  // Meldung und KI-Seite zählen gleich (4 zugeordnet, 1 Vorschlag) – der Vorschlag gilt nicht als zugeordnet.
  await expect(abschnitt.getByRole('button', { name: /^5 Zuordnungen der KI ansehen/ })).toBeVisible();
});

test('Nur fragen (Anbieter mit Kosten): Aufgabe in „Zu erledigen“, „Jetzt einordnen“ startet den Lauf', async ({ page }) => {
  await eingang(page, 'einlesen_fragen');
  await page.getByRole('button', { name: 'Dateien wählen' }).click();
  await expect(page.locator('[data-eingangsmeldung]')).toContainText('Vorschau:');
  // Kein Lauf ohne Zustimmung.
  await expect(page.locator('[data-ki-status]')).toHaveCount(0);
  await page.getByRole('navigation', { name: 'Bereiche' }).getByRole('button', { name: /^Start/ }).click();
  const liste = page.locator('[data-zu-erledigen]');
  await liste.waitFor();
  const alle = liste.getByRole('button', { name: /^Alle \d+ zeigen$/ });
  if (await alle.isVisible()) await alle.click();
  const aufgabe = liste.locator('[data-aufgabe]').filter({ hasText: 'Die KI kann 6 neue Buchungen und 1 Vertragsvorschlag einordnen – starten?' });
  await aufgabe.locator('.aufgabe__zeile').click();
  await expect(aufgabe).toContainText('Geschätzte Kosten für die Kategorien: höchstens');
  await expect(aufgabe.locator('.aufgabe__etikett')).toHaveText('KI');
  await eingangsmeldungSchliessen(page);
  await page.mouse.move(700, 5);
  await expect(aufgabe).toHaveScreenshot('nach-einlesen-aufgabe.png');
  await aufgabe.getByRole('button', { name: 'Jetzt einordnen' }).click();
  await expect(page.locator('.meldung').filter({ hasText: '9 neue Buchungen eingelesen' })).toBeVisible({
    timeout: 15_000,
  });
});

test('Einstellung unter System › KI und Automatik: passend zum Anbieter, automatisch, nur fragen, aus', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=ki&szenario=einlesen');
  const abschnitt = await zuKi(page);
  await expect(abschnitt.locator('[data-nach-einlesen-status]')).toHaveText('automatisch (kostenloses Modell)');
  const gruppe = abschnitt.getByRole('group', { name: 'Was nach dem Einlesen geschieht' });
  await expect(gruppe.getByRole('radio')).toHaveCount(4);
  await expect(gruppe.getByRole('radio', { name: /Passend zum Anbieter/ })).toBeChecked();
  await page.mouse.move(700, 5);
  await expect(abschnitt).toHaveScreenshot('nach-einlesen-einstellung.png', { maxDiffPixelRatio: 0.02 });
  // Mit der Tastatur: Pfeil nach unten wählt die nächste Möglichkeit.
  // click statt check: Die Auswahl wird erst nach der Antwort des Kerns gesetzt (gesteuertes Feld).
  await gruppe.getByRole('radio', { name: /Nur fragen/ }).click();
  await expect(abschnitt.locator('[data-nach-einlesen-status]')).toHaveText('nur fragen');
  await expect(abschnitt.locator('[data-nach-einlesen-text]')).toContainText('fragt eine Aufgabe');
  await gruppe.getByRole('radio', { name: /^Aus/ }).click();
  await expect(abschnitt.locator('[data-nach-einlesen-status]')).toHaveText('aus');
  // Sprung „Einstellung ändern →“ aus „Zu erledigen“ öffnet den Abschnitt.
  await oeffne(page, 'zustand=offen&seite=ki&reiter=nach-einlesen');
  await expect(page.locator('[data-nach-einlesen] .abschnitt__knopf')).toHaveAttribute('aria-expanded', 'true');
  // Ohne KI ehrlich: Regeln und Händlerwissen ordnen zu.
  await expect(page.locator('[data-nach-einlesen-status]')).toHaveText('KI aus');
  await expect(page.locator('[data-nach-einlesen-text]')).toContainText('Regeln und Händlerwissen');
});

test('Dunkel und 900 px: Statusanzeige und Abschnitt ohne seitliches Überlaufen', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.setViewportSize({ width: 900, height: 900 });
  await eingang(page, 'einlesen', 'halt');
  await page.getByRole('button', { name: 'Dateien wählen' }).click();
  const status = page.locator('[data-ki-status]');
  await expect(status.locator('[data-ki-status-warten]')).toHaveText('Das Modell antwortet seit 2 s');
  await ohneUeberlauf(page, 'Statusanzeige');
  await page.mouse.move(450, 5);
  await expect(status).toHaveScreenshot('nach-einlesen-status-dunkel.png');
  await status.getByRole('button', { name: 'Abbrechen' }).focus();
  await page.keyboard.press('Enter');
  await expect(status).toHaveCount(0);
  await eingangsmeldungSchliessen(page);
  const abschnitt = await zuKi(page);
  await ohneUeberlauf(page, 'Nach dem Einlesen');
  await page.mouse.move(450, 5);
  await expect(page.locator('.meldung')).toHaveCount(0, { timeout: 12_000 });
  await expect(abschnitt).toHaveScreenshot('nach-einlesen-einstellung-dunkel.png', { maxDiffPixelRatio: 0.02 });
});
