import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffneSeite, vorlaeufigInfo } from './hilfen';

// S2 · Steuern › Betriebe und Übergabe an WISO.
// Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json): Grafikdesign (Lena) und Fotografie (Tom).

async function oeffneBetriebe(page: Page) {
  await oeffneSeite(page, 'steuern&reiter=betriebe');
  await page.locator('[data-euer-zeile]').first().waitFor();
}

/** Klappt einen Bereich (Journal, Forderungen, Anlagen, Rücklage) auf, falls er zu ist. */
async function bereich(page: Page, kennung: string) {
  const knopf = page.locator(`[data-bereich="${kennung}"] .abschnitt__knopf`);
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
}

/** Wählt den Betrieb in der Kopfleiste. */
async function betriebWaehlen(page: Page, name: string) {
  await page.locator('[data-betrieb-wahl]').selectOption({ label: name });
  await expect(page.locator('[data-betrieb-wahl] option:checked')).toHaveText(name);
}

async function oeffneUebergabe(page: Page) {
  await oeffneSeite(page, 'steuern&reiter=übergabe-an-wiso');
  await page.locator('[data-uebergabe-teil]').first().waitFor();
}

/** Klappt einen Teil der Übergabe auf. */
async function teil(page: Page, titel: string) {
  const knopf = page.getByRole('region', { name: titel }).locator('.abschnitt__knopf');
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
}

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

test.describe('Bildvergleich Betriebe', () => {
  test('betriebe', async ({ page }) => {
    await oeffneBetriebe(page);
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('betriebe.png', { fullPage: true });
  });

  test('betrieb-forderung-panel', async ({ page }) => {
    await oeffneBetriebe(page);
    await bereich(page, 'forderungen');
    await page.getByRole('button', { name: /^Agentur Nordlicht/ }).click();
    await page.locator('[data-seitenpanel]').waitFor();
    // Der Klick in die Liste kann die Seite verschieben; das Bild zeigt den Dialog über dem Seitenanfang.
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('betrieb-forderung-panel.png');
  });

  test('uebergabe', async ({ page }) => {
    await oeffneUebergabe(page);
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('uebergabe.png', { fullPage: true });
  });

  test('betriebe dunkel und schmal', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.setViewportSize({ width: 900, height: 900 });
    await oeffneBetriebe(page);
    await betriebWaehlen(page, 'Fotografie');
    await ohneUeberlauf(page, 'Betriebe schmal');
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('betriebe-dunkel-schmal.png', {
      fullPage: true,
      // Auswahlfelder in der Kopfleiste zeichnet jede Chrome-Version etwas anders (gemessen 1 %).
      maxDiffPixelRatio: 0.02,
    });
  });
});

test('Betriebe: Kennzahlen mit Rechenweg, gleiche Zahl = gleicher Wert', async ({ page }) => {
  await oeffneBetriebe(page);
  // Grafikdesign 2026: Regelbesteuerung ab 01.07., Zahlen wie im Kern gerechnet.
  await expect(page.getByText('Regelbesteuerung (mit Umsatzsteuer) ab 01.07.2026, davor Kleinunternehmer')).toBeVisible();
  await expect(await vorlaeufigInfo(page.locator('[data-betrieb-vorlaeufig]'))).toContainText('Das Jahr läuft noch bis 31.12.2026');
  await page.keyboard.press('Escape');
  const karten = page.locator('.kennzahl');
  await expect(karten).toHaveCount(5);
  await expect(karten.nth(0)).toContainText('200,00 €');
  await expect(karten.nth(1)).toContainText('320,90 €');
  await expect(karten.nth(2)).toContainText('−120,90 €');
  await expect(karten.nth(2)).toContainText('vorläufig');
  await expect(karten.nth(3)).toContainText('22,97 €');
  // Rechenweg im Seitenpanel, Esc schließt.
  await karten.nth(2).getByRole('button', { name: 'Wie gerechnet?' }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.locator('.rechenweg li')).toHaveCount(3);
  await expect(panel.locator('.rechenweg__ergebnis')).toContainText('−120,90 €');
  const alle: Record<string, Set<string>> = {};
  const merken = (gefunden: Record<string, string[]>) => {
    for (const [name, texte] of Object.entries(gefunden)) {
      const menge = (alle[name] ??= new Set());
      texte.forEach((text) => menge.add(text));
    }
  };
  merken(await kennzahlen(page));
  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);
  // Die Summen der Anlage EÜR stehen auch in der Übergabe – mit demselben Wert.
  await page.locator('[data-euer-zeile="abschreibung"] summary').click();
  await expect(page.locator('[data-euer-zeile="abschreibung"]')).toContainText('Rechner mit Bildschirm');
  for (const kennung of ['journal', 'forderungen', 'anlagen', 'ruecklage']) {
    await bereich(page, kennung);
    merken(await kennzahlen(page));
  }
  await oeffneUebergabe(page);
  merken(await kennzahlen(page));
  expect(Object.keys(alle).length).toBeGreaterThan(10);
  for (const [name, texte] of Object.entries(alle)) {
    expect([...texte], `Kennzahl „${name}“ hat überall denselben Text`).toHaveLength(1);
  }
});

test('Betriebe: Betrieb und Jahr wechseln, Journalzeile im Seitenpanel', async ({ page }) => {
  await oeffneBetriebe(page);
  await expect(page.locator('#kopf-kontext').getByLabel('Betrieb')).toBeVisible();
  await betriebWaehlen(page, 'Fotografie');
  await expect(page.getByText('Kleinunternehmer (ohne Umsatzsteuer)')).toBeVisible();
  await bereich(page, 'journal');
  // Kleinunternehmer: keine Umsatzsteuer-Kennzahl.
  await expect(page.locator('.kennzahl')).toHaveCount(4);
  await expect(page.locator('.kennzahl').nth(2)).toContainText('−264,26 €');
  // Privat bezahlte Betriebsausgabe: nur der betriebliche Anteil zählt.
  const zeile = page.getByRole('button', { name: /^25\.11\.2026 Mobilfunk 11\/2026, betrieblicher Anteil 50 %/ });
  await expect(zeile).toContainText('−22,50 €');
  await zeile.click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('privat bezahlt über Girokonto Tom');
  await expect(panel).toContainText('Telefon und Internet');
  await panel.getByRole('button', { name: 'Ändern' }).click();
  await expect(panel.getByLabel('Davon für den Betrieb in €')).toHaveValue('22,50');
  await panel.getByRole('button', { name: 'Abbrechen' }).click();
  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);
  await expect(zeile).toBeFocused();
  // Vorjahr: Die Kamera wird schon abgeschrieben, sonst zählt nichts.
  await page.locator('#kopf-kontext').getByLabel('Jahr').selectOption('2025');
  await bereich(page, 'journal');
  await expect(page.getByText('Noch keine Zeile in diesem Jahr.')).toBeVisible();
  await expect(page.locator('.kennzahl').nth(1)).toContainText('285,71 €');
});

test('Forderung: Rest mit Rechenweg, Zahlung erwartet, Formular prüft Eingaben', async ({ page }) => {
  await oeffneBetriebe(page);
  // Zugeklappt steht die offene Summe in der Kopfzeile.
  await expect(page.locator('[data-bereich="forderungen"] .abschnitt__knopf')).toContainText('Offene Forderungen: 1.190,00 €');
  await bereich(page, 'forderungen');
  await expect(page.locator('[data-rechnung-zeile]')).toHaveCount(2);
  // Bezahlte Rechnung: Zahlung ist die vorhandene Buchung vom 20.10.
  await page.getByRole('button', { name: /^Beispiel GmbH/ }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.locator('.pille').first()).toHaveText('bezahlt');
  await expect(panel).toContainText('Zahlung am 20.10.2026');
  await expect(panel.locator('.rechenweg__ergebnis').first()).toContainText('0,00 €');
  // Offene Rechnung (erst den Dialog schließen; die Liste liegt dahinter).
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: /^Agentur Nordlicht/ }).click();
  await expect(panel.locator('.pille').first()).toHaveText('fällig am 14.12.2026');
  await expect(panel).toContainText('190,00 € (19 %)');
  await panel.getByLabel('Zahlung erwartet am').fill('morgen');
  await panel.getByRole('button', { name: 'Übernehmen' }).click();
  await expect(panel.getByRole('alert')).toContainText('als Datum angeben');
  await panel.getByLabel('Zahlung erwartet am').fill('13.01.2027');
  await panel.getByRole('button', { name: 'Übernehmen' }).click();
  await expect(panel.getByRole('alert')).toHaveCount(0);
  // Neue Rechnung: Pflichtangaben werden mit verständlichem Text geprüft.
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: '+ Rechnung an Kunden' }).click();
  await expect(page.getByRole('heading', { name: 'Rechnung an einen Kunden' })).toBeVisible();
  await panel.getByRole('button', { name: 'Speichern' }).click();
  await expect(panel.getByRole('alert')).toHaveText('Bitte angeben, wer zahlen soll.');
  // Höchstens ein roter Hauptknopf im Dialog, einer auf der Seite.
  expect(await panel.locator('.knopf--haupt:visible').count()).toBeLessThanOrEqual(1);
  await page.keyboard.press('Escape');
  await expect(page.locator('.knopf--haupt:visible')).toHaveCount(1);
});

test('Buchung zuordnen: Suche über alle Konten, Formular mit Zeile der EÜR', async ({ page }) => {
  await oeffneBetriebe(page);
  await page.getByRole('button', { name: 'Buchung zuordnen' }).click();
  const panel = page.locator('[data-seitenpanel]');
  await panel.getByLabel('Buchung suchen').fill('tankstelle 29.11');
  await expect(panel.locator('[data-buchung]')).toHaveCount(1);
  await panel.locator('[data-buchung]').click();
  await expect(panel.getByLabel('Was ist das?')).toHaveValue('ausgabe');
  await panel.getByRole('button', { name: 'Speichern' }).click();
  await expect(panel.getByRole('alert')).toHaveText('Bitte wählen, in welche Zeile der EÜR die Ausgabe gehört.');
  await panel.getByLabel('Zeile der Anlage EÜR').selectOption('reisekosten');
  await panel.getByRole('button', { name: 'Speichern' }).click();
  await expect(panel).toHaveCount(0);
});

test('Anlagen und Rücklage: Abschreibung mit Verlauf, Steuer eintragen', async ({ page }) => {
  await oeffneBetriebe(page);
  await bereich(page, 'anlagen');
  await page.getByRole('button', { name: /^Rechner mit Bildschirm/ }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('Anschaffungskosten, verteilt auf 36 Monate');
  await expect(panel.getByRole('row')).toHaveCount(5); // Kopf + 2026 bis 2029
  await expect(panel.getByRole('row').nth(1)).toContainText('240,00 €');
  await expect(panel.getByRole('row').nth(1)).toContainText('1.200,00 €');
  await page.keyboard.press('Escape');
  await bereich(page, 'ruecklage');
  await expect(page.getByText('Noch keine Rücklage eingerichtet: Es ist nichts für Steuern reserviert.')).toBeVisible();
  await expect(page.locator('[data-steuer-zeile]')).toHaveCount(1);
  await expect(page.locator('[data-steuer-zeile]')).toContainText('laut Bescheid');
  await page.getByRole('button', { name: 'Rücklage einrichten' }).click();
  await expect(panel.getByLabel('Auf welchem Konto liegt das Geld?')).toBeVisible();
  await expect(panel).toContainText('Es wird nichts umgebucht');
});

test('Übergabe an WISO: Status je Posten, Jahresstand, Export und Druck', async ({ page }) => {
  await oeffneUebergabe(page);
  await expect(page.locator('[data-fassung]')).toHaveText('Noch nicht bestätigt');
  await expect(page.getByText('16 Posten · 14 offen · 1 in WISO vorhanden · 1 abgeglichen')).toBeVisible();
  // Oben: wie es weitergeht; Hauptzeile „Stand …“, die Prüfsumme nur unter „Einzelheiten“.
  const schritte = page.locator('[data-schritte] li');
  await expect(schritte).toHaveCount(3);
  await expect(schritte.nth(0)).toHaveText('Als ZIP speichern und entpacken.');
  await expect(schritte.nth(1)).toContainText('„Fuer-die-WISO-Steuer-Box“ in die WISO-Steuer-Box ziehen');
  await expect(schritte.nth(2)).toContainText('je Zeile abhaken');
  await expect(page.locator('[data-stand]')).toHaveText('Stand 30.11.2026');
  await expect(page.locator('[data-steuerbox]')).toHaveText('Keine Belege als Datei · 4 auf Papier · 10 fehlen');
  await expect(page.getByText('Prüfsumme über den heutigen Inhalt')).toBeHidden();
  await page.locator('[data-einzelheiten] .abschnitt__knopf').click();
  await expect(page.getByText('Prüfsumme über den heutigen Inhalt')).toBeVisible();
  await expect(page.locator('[data-einzelheiten]')).toContainText('lädt nichts hoch, schickt keine E-Mail');
  // Privat: Erfassungsliste aus der Steuermappe (dieselben Summen), mit offenen Fragen.
  const privat = page.getByRole('region', { name: 'Privat · Tom' });
  // Zugeklappt: nur die Kurzform („2 Punkte offen“, „vorläufig“) in der Kopfzeile, keine Sätze.
  await expect(privat.locator('[data-hinweis-kurz]')).toHaveText('2 Punkte offen');
  await expect(privat).not.toContainText('Offen in der Steuermappe');
  const grafik = page.getByRole('region', { name: 'Betrieb Grafikdesign' });
  await expect(grafik.locator('[data-hinweis-kurz]')).toHaveText('vorläufig');
  await expect(grafik).toContainText('Verlust −120,90 €');
  await teil(page, 'Privat · Tom');
  // Aufgeklappt stehen die Sätze.
  await expect(privat).toContainText('Offen in der Steuermappe');
  await expect(privat).toContainText('Handwerkerleistungen (nur Arbeitskosten)');
  await expect(privat).toContainText('180,00 €');
  // Je Posten der Stand der Belege: fehlt oder auf Papier.
  await expect(privat.locator('[data-uebergabe-posten="privat:1:handwerker"] [data-belege]')).toHaveText('Beleg fehlt');
  await expect(privat.locator('[data-uebergabe-posten="privat:1:arbeitsmittel"] [data-belege]')).toHaveText('auf Papier');
  await expect(privat).toContainText('Offen in der Steuermappe');
  // Posten im Seitenpanel: Einzelposten und Status.
  await teil(page, 'Betrieb Grafikdesign');
  await page.getByRole('button', { name: /^Fortbildung und Fachliteratur/ }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByRole('button', { name: 'abgeglichen', pressed: true })).toBeVisible();
  await expect(panel).toContainText('22.10.2026 · Fachbuch Typografie');
  // Belege für die WISO-Steuer-Box: ehrlich, wenn einer fehlt.
  await expect(panel.locator('[data-steuerbox-belege]')).toContainText('22.10.2026 · Fachbuch Typografie');
  await expect(panel.locator('[data-steuerbox-belege]')).toContainText('Fehlt – im Haushaltsbuch liegt kein Beleg dazu.');
  // Stand setzen: Dialog schließt, kurze Meldung, Fokus zurück auf die Zeile.
  await panel.getByRole('button', { name: 'in WISO vorhanden' }).click();
  await expect(panel).toHaveCount(0);
  await expect(page.locator('.meldungen')).toContainText('„Fortbildung und Fachliteratur“: in WISO vorhanden.');
  await expect(page.getByRole('button', { name: /^Fortbildung und Fachliteratur/ })).toBeFocused();
  // Export: Meldung aus dem Kern (in der Vorschau nachgespielt).
  await page.getByRole('button', { name: 'Als ZIP speichern' }).click();
  await expect(page.locator('.meldungen')).toContainText('Uebergabe-WISO-2026.zip');
  await expect(page.getByRole('button', { name: 'Jahresstand 2026 bestätigen' })).toHaveClass(/knopf--haupt/);
  // Druckfassung: ohne Seitenleiste und Knöpfe, dafür mit Journal, Anlagenverzeichnis und Prüfsumme.
  await page.emulateMedia({ media: 'print' });
  await expect(page.getByRole('navigation', { name: 'Bereiche' })).toBeHidden();
  await expect(page.getByRole('button', { name: 'Drucken' })).toBeHidden();
  await expect(page.locator('.ub-druckkopf')).toContainText('Übergabe an WISO 2026 · Beispielhaushalt');
  await expect(page.getByRole('heading', { name: 'Anlagenverzeichnis' }).first()).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Journal' }).first()).toBeVisible();
});

test('Nur ansehen: keine Knöpfe zum Ändern', async ({ page }) => {
  await oeffneSeite(page, 'steuern&reiter=betriebe&nurlesen=1');
  await page.locator('[data-euer-zeile]').first().waitFor();
  await bereich(page, 'journal');
  await expect(page.getByRole('button', { name: 'Buchung zuordnen' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Betrieb bearbeiten' })).toHaveCount(0);
  await page.locator('[data-posten-zeile]').first().click();
  await expect(page.locator('[data-seitenpanel]').getByRole('button', { name: 'Ändern' })).toHaveCount(0);
});
