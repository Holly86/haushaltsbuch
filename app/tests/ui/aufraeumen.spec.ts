// Schritt 10 · A · Aufräumen: Hinweise in drei Stufen, „vorläufig“ als Zeichen, Module ein- und
// ausblenden, „Zu erledigen“ mit Bündeln, übliche Einstellungen zuerst, Menüs statt Knopfreihen.
import { expect, test } from '@playwright/test';
import { gruppeOeffnen, oeffne, oeffneSeite, unterseite } from './hilfen';

test('Hinweis: „Verstanden“ blendet aus, System › Haushalt zeigt ihn wieder', async ({ page }) => {
  await oeffneSeite(page, 'auswertungen');
  // Einstieg ist „Ausgaben durchsehen“; hier geht es um die Ansicht mit Frage, Diagramm und Export.
  await page.locator('[data-ansicht="ausgaben_kategorie"]').click();
  await page.locator('[data-haupt-diagramm] > .aw-diagramm').waitFor();
  const hinweis = page.locator('[data-hinweis="auswertung.ohne_ki"]');
  await expect(hinweis).toContainText('Die KI ist aus');
  await expect(hinweis).toHaveAttribute('data-hinweis-stufe', 'hinweis');
  await hinweis.getByRole('button', { name: 'Verstanden' }).click();
  await expect(hinweis).toHaveCount(0);

  // Gemerkt im Haushalt: auch nach dem Wechsel der Seite bleibt er weg.
  await gruppeOeffnen(page, 'system');
  await unterseite(page, 'Haushalt').click();
  const abschnitt = page.locator('[data-hinweise-einstellung]');
  await expect(abschnitt).toContainText('1 Hinweis ausgeblendet');
  await abschnitt.getByRole('button', { name: 'Hinweise und Erklärungen' }).click();
  await expect(abschnitt.locator('[data-ausgeblendet="auswertung.ohne_ki"]')).toContainText('Überblick › Auswertungen: Fragen ohne KI');
  await abschnitt.locator('[data-hinweise-zuruecksetzen]').click();
  await expect(abschnitt).toContainText('1 Hinweis wird wieder gezeigt.');
  await expect(abschnitt).toContainText('Kein Hinweis ausgeblendet');
  await expect(abschnitt.locator('[data-hinweise-zuruecksetzen]')).toBeDisabled();

  await unterseite(page, 'Auswertungen').click();
  await expect(page.locator('[data-hinweis="auswertung.ohne_ki"]')).toBeVisible();
});

test('Hinweise: einer steht da, die anderen hinter „n weitere“; Achtung hat kein „Verstanden“', async ({ page }) => {
  await oeffneSeite(page, 'auswertungen');
  // Einstieg ist „Ausgaben durchsehen“; hier geht es um die Ansicht mit Frage, Diagramm und Export.
  await page.locator('[data-ansicht="ausgaben_kategorie"]').click();
  await page.locator('[data-haupt-diagramm] > .aw-diagramm').waitFor();
  const stapel = page.locator('[data-aw-hinweise]');
  await expect(stapel.locator('.hw')).toHaveCount(1);
  await expect(stapel.locator('.hw')).toContainText('ohne Kategorie');
  await stapel.locator('[data-hinweise-weitere]').click();
  await expect(stapel.locator('.hw')).toHaveCount(3);
  await expect(stapel).toContainText('Noch nicht durch Kontoauszüge belegt');
  await expect(stapel).toContainText('Der Zeitraum läuft noch');
  // Der Hinweis mit dem nächsten Schritt lässt sich nicht ausblenden, die anderen schon.
  await expect(stapel.locator('.hw').filter({ hasText: 'ohne Kategorie' }).getByRole('button', { name: 'Verstanden' })).toHaveCount(0);
  await stapel.locator('[data-hinweis="auswertung.zeitraum_laeuft"]').getByRole('button', { name: 'Verstanden' }).click();
  await expect(stapel.locator('[data-hinweis="auswertung.zeitraum_laeuft"]')).toHaveCount(0);

  // Achtung (Begründung „vorläufig“ im Dialog des Kontos) bleibt und bietet kein „Verstanden“.
  await oeffneSeite(page, 'konten');
  await page.locator('[data-konto-zeile="3"]').click();
  const achtung = page.getByRole('dialog').locator('[data-hinweis-stufe="achtung"]').first();
  await expect(achtung).toContainText('Kontoauszüge belegen den Stand bis 31.10.2026');
  await expect(achtung.getByRole('button', { name: 'Verstanden' })).toHaveCount(0);
});

test('Erklärungen „nie“: ausblendbare Hinweise fehlen, Achtung und „vorläufig“ bleiben', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=auswertungen&hinweise=nie');
  // Einstieg der Seite ist „Ausgaben durchsehen“; diese Tests gelten der Ansicht mit Diagramm.
  await page.locator('[data-ansicht="ausgaben_kategorie"]').click();
  await page.locator('[data-kennzahl]').first().waitFor();
  await expect(page.locator('[data-hinweis="auswertung.ohne_ki"]')).toHaveCount(0);
  await expect(page.locator('[data-aw-hinweise] .hw')).toHaveCount(1); // der mit dem nächsten Schritt
  await expect(page.locator('[data-hinweise-weitere]')).toHaveCount(0);
  await expect(page.locator('.kennzahl [data-vorlaeufig]').first()).toBeVisible();
  await expect(page.locator('.datenstand')).toContainText('1 Konto vorläufig');
});

test('Erklärungen „immer“: alle Hinweise stehen da, ohne „Verstanden“', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=auswertungen&hinweise=immer');
  // Einstieg der Seite ist „Ausgaben durchsehen“; diese Tests gelten der Ansicht mit Diagramm.
  await page.locator('[data-ansicht="ausgaben_kategorie"]').click();
  await page.locator('[data-kennzahl]').first().waitFor();
  await expect(page.locator('[data-aw-hinweise] .hw')).toHaveCount(3);
  await expect(page.getByRole('button', { name: 'Verstanden' })).toHaveCount(0);
});

test('„vorläufig“ ist ein Zeichen an der Zahl; die Kurzinfo nennt den Grund', async ({ page }) => {
  await oeffneSeite(page, 'auswertungen');
  // Einstieg ist „Ausgaben durchsehen“; hier geht es um die Ansicht mit Frage, Diagramm und Export.
  await page.locator('[data-ansicht="ausgaben_kategorie"]').click();
  await page.locator('[data-haupt-diagramm] > .aw-diagramm').waitFor();
  await expect(page.locator('.hw--achtung')).toHaveCount(0); // kein Kasten mehr
  const zeichen = page.locator('.kennzahl [data-vorlaeufig]').first();
  await expect(zeichen).toHaveText(/vorläufig/);
  await zeichen.click();
  const fenster = page.getByRole('dialog', { name: 'Warum vorläufig?' });
  await expect(fenster).toContainText('Vorläufig: Für Girokonto Lena (belegt bis 31.10.2026) fehlen Kontoauszüge für mehr als 20 Tage bis 30.11.2026.');
  await page.keyboard.press('Escape');
  await expect(fenster).toHaveCount(0);
  await expect(zeichen).toBeFocused();

  // Kontenliste: Zeichen in der Zeile, Kurzinfo als Tooltip; kein Absatz mehr unter der Tabelle.
  await oeffneSeite(page, 'konten');
  const inZeile = page.locator('[data-konto-zeile="3"] [data-vorlaeufig]');
  await expect(inZeile).toContainText('vorläufig · Nachweis bis 31.10.');
  await expect(inZeile).toHaveAttribute('title', 'Seit 30 Tagen ohne Nachweis – belegt bis 31.10.2026. Ab 20 Tagen gilt der Stand als vorläufig.');
  await expect(page.locator('.tabelle__fuss')).toHaveCount(0);
});

test('Module: ausblenden nimmt Menü, „+ Neu“ und Aufgaben weg; einblenden stellt alles her', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=einstellungen&reiter=haushalt');
  const module = page.locator('[data-module]');
  await expect(module).toContainText('Alle Module eingeblendet');
  await expect(page.locator('[data-zaehler="start"]')).toHaveText('14');

  // Nebenkosten (eine Aufgabe „Einwand“) und Energie ausblenden.
  await module.locator('[data-modul="nebenkosten"]').getByRole('switch').click();
  await expect(module).toContainText('„Nebenkosten“ ist ausgeblendet. Die Daten bleiben erhalten.');
  await module.locator('[data-modul="energie"]').getByRole('switch').click();
  await expect(module).toContainText('2 Module ausgeblendet');
  await expect(module.locator('[data-modul="energie"]')).toContainText('ausgeblendet seit 30.11.2026');
  await expect(page.locator('[data-zaehler="start"]')).toHaveText('13');

  await gruppeOeffnen(page, 'besitz');
  await expect(unterseite(page, 'Gegenstände')).toBeVisible();
  await expect(unterseite(page, 'Energie')).toHaveCount(0);
  await expect(unterseite(page, 'Nebenkosten')).toHaveCount(0);

  await page.getByRole('button', { name: '+ Neu' }).click();
  await expect(page.locator('[data-neu="kauf"]')).toBeVisible();
  await expect(page.locator('[data-neu="zaehlerstand"]')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(page.locator('dialog[open]')).toHaveCount(0);

  await page.locator('[data-unterseite="start:"]').click();
  await page.getByRole('button', { name: 'Alle 13 zeigen' }).click();
  await expect(page.locator('[data-zu-erledigen]')).not.toContainText('Nebenkosten 2025');

  // Auch Besitz ausblenden: Die Gruppe hat keine Unterseite mehr und verschwindet.
  await gruppeOeffnen(page, 'system');
  await unterseite(page, 'Haushalt').click();
  await page.locator('[data-modul="besitz"]').getByRole('switch').click();
  await expect(page.locator('[data-gruppe="besitz"]')).toHaveCount(0);
  await expect(page.locator('[data-zaehler="start"]')).toHaveText('12');

  // Wieder einblenden: alles ist wieder da.
  for (const m of ['besitz', 'energie', 'nebenkosten']) {
    await page.locator(`[data-modul="${m}"]`).getByRole('switch').click();
    await expect(page.locator(`[data-modul="${m}"]`).getByRole('switch')).toBeChecked();
  }
  await expect(page.locator('[data-module]')).toContainText('Alle Module eingeblendet');
  await expect(page.locator('[data-zaehler="start"]')).toHaveText('14');
  await gruppeOeffnen(page, 'besitz');
  await expect(unterseite(page, 'Energie')).toBeVisible();
});

test('Module: Sprung auf eine ausgeblendete Seite sagt, wo sie sich einblenden lässt', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=besitz&reiter=energie&module=energie');
  const karte = page.locator('[data-modul-ausgeblendet]');
  await expect(karte).toContainText('„Energie“ ist ausgeblendet. Die Daten sind noch da.');
  await karte.getByRole('button', { name: 'Module einblenden →' }).click();
  await expect(page.locator('[data-module]')).toContainText('1 Modul ausgeblendet');
  await expect(page.locator('[data-modul="energie"]').getByRole('switch')).not.toBeChecked();
});

test('Module: Steuern und Betrieb aus – die Gruppe Steuern fehlt; die Ansichtsfassung verschwindet mit ihrem Modul', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=einstellungen&reiter=daten-und-sicherung&module=steuern,betrieb,notfall');
  await page.getByRole('button', { name: 'Jetzt sichern' }).waitFor();
  await expect(page.locator('[data-gruppe="steuern"]')).toHaveCount(0);
  await expect(page.locator('[data-gruppe="besitz"]')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Ansichtsfassung' })).toHaveCount(0);
});

test('Zu erledigen: fünf Punkte sofort, gleichartige Aufgaben als Bündel', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=start&szenario=viele');
  const liste = page.locator('[data-zu-erledigen]');
  // 22 Aufgaben stehen als 15 Punkte da; der Zähler in der Seitenleiste zählt Punkte.
  await expect(liste.getByRole('heading')).toHaveText('Was braucht Aufmerksamkeit? (15)');
  await expect(page.locator('[data-zaehler="start"]')).toHaveText('15');
  await expect(liste.locator('[data-punkt]')).toHaveCount(5);
  // Rangfolge: Achtung (Engpass, Stand weicht ab), dann nahe Fristen, dann Geld.
  await expect(liste.locator('[data-punkt]').nth(0)).toContainText('Engpass');
  await expect(liste.locator('[data-punkt]').nth(1)).toContainText('Stand weicht ab');
  await expect(liste.locator('[data-punkt]').nth(2)).toContainText('Kündigung: Kfz-Versicherung');
  await expect(liste.locator('[data-punkt]').nth(3)).toContainText('Rückgabe bis 04.12.');
  await expect(liste.locator('[data-punkt]').nth(4)).toContainText('Neue Lastschrift');

  await liste.getByRole('button', { name: 'Alle 15 zeigen' }).click();
  await expect(liste.locator('[data-punkt]')).toHaveCount(15);
  const buendel = liste.locator('[data-buendel="b:erfassen.auszug_fehlt"]');
  await expect(buendel).toContainText('Kontoauszug fehlt für 5 Konten');
  await expect(buendel.locator('[data-aufgabe]')).toHaveCount(0);
  await buendel.getByRole('button', { name: /Kontoauszug fehlt für 5 Konten/ }).click();
  await expect(buendel.locator('[data-aufgabe]')).toHaveCount(5);
  await expect(buendel.getByRole('button', { name: 'Zum Eingang' })).toBeVisible();

  // Eine Aufgabe im Bündel beantworten: Das Bündel bleibt mit vier Aufgaben stehen.
  await buendel.getByRole('button', { name: /Kontoauszug für Sparbuch Oma fehlt/ }).click();
  await buendel.getByRole('button', { name: 'Ist in Ordnung' }).click();
  await expect(liste).toContainText('Erledigt: Kontoauszug für Sparbuch Oma fehlt');
  await expect(liste.locator('[data-buendel="b:erfassen.auszug_fehlt"] [data-aufgabe]')).toHaveCount(4);
  await expect(liste.locator('[data-punkt]')).toHaveCount(15);

  // Der Sprung des Bündels führt zum Eingang.
  await liste.locator('[data-buendel="b:erfassen.auszug_fehlt"]').getByRole('button', { name: 'Zum Eingang' }).click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Eingang');
});

test('Zu erledigen: der Beispielhaushalt zeigt fünf von vierzehn, ohne Bündel', async ({ page }) => {
  await oeffneSeite(page, 'start');
  const liste = page.locator('[data-zu-erledigen]');
  await expect(liste.locator('[data-punkt]')).toHaveCount(5);
  await expect(liste.locator('[data-buendel]')).toHaveCount(0);
  await expect(liste).toContainText('das Wichtigste zuerst');
  await liste.getByRole('button', { name: 'Alle 14 zeigen' }).click();
  await expect(liste.locator('[data-punkt]')).toHaveCount(14);
  // Routine steht am Ende.
  await expect(liste.locator('[data-punkt]').last()).toContainText('Kontoauszug für Girokonto Lena fehlt');
});

test('Berechnung: übliche Einstellungen zuerst, der Rest hinter „Weitere Einstellungen“', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=einstellungen&reiter=berechnung');
  const plan = page.locator('[data-es-gruppe="plan"]');
  await expect(plan.locator('[data-einstellung="rechnen.mindestreserve_cent"]')).toBeVisible();
  await expect(plan.locator('[data-einstellung="plan.band_prozent"]')).toHaveCount(0);
  const weitere = plan.locator('[data-es-weitere="plan"]');
  await expect(weitere.getByRole('button', { name: /Weitere Einstellungen \(\d+\)/ })).toHaveAttribute('aria-expanded', 'false');
  await weitere.getByRole('button', { name: /Weitere Einstellungen/ }).click();
  await expect(plan.locator('[data-einstellung="plan.band_prozent"]')).toBeVisible();
  // Die Frist für „vorläufig“ ist eine Einstellung mit Standard 20 Tage.
  await page.getByRole('button', { name: 'Eingang und Kontoauszüge' }).click();
  const frist = page.locator('[data-einstellung="konten.vorlaeufig_nach_tagen"]');
  await expect(frist).toContainText('Kontostand gilt als vorläufig nach');
  await expect(frist).toContainText('20 Tage');
  // Die Erinnerung an den nächsten Abgleich hat keine eigene Frist mehr: Sie folgt „vorläufig“ und lässt sich nur abschalten.
  const erinnern = page.locator('[data-einstellung="konten.abgleich_erinnerung"]');
  await expect(erinnern).toContainText('An den Abgleich mit der Banking-App erinnern');
  await expect(erinnern).toContainText('sobald der Stand vorläufig wird');
  await expect(page.locator('[data-einstellung="konten.abgleich_erinnern_tage"]')).toHaveCount(0);
  // Die Haushaltsgröße steht nicht mehr hier, sondern unter Haushalt.
  await expect(page.locator('[data-einstellung="vergleich.haushaltsgroesse"]')).toHaveCount(0);
  await unterseite(page, 'Haushalt').click();
  await expect(page.locator('select[data-einstellung="vergleich.haushaltsgroesse"]')).toHaveValue('3');
});

test('Auswertungen: „Speichern als“ ist ein Menü; gesperrte Punkte nennen den Grund; eine Zeile hat keine Summenzeile', async ({ page }) => {
  await oeffneSeite(page, 'auswertungen');
  // Einstieg ist „Ausgaben durchsehen“; hier geht es um die Ansicht mit Frage, Diagramm und Export.
  await page.locator('[data-ansicht="ausgaben_kategorie"]').click();
  await page.locator('[data-haupt-diagramm] > .aw-diagramm').waitFor();
  await expect(page.locator('[data-export]')).toHaveCount(0);
  await page.locator('[data-export-menue]').click();
  const menue = page.getByRole('menu', { name: 'Speichern als' });
  await expect(menue.getByRole('menuitem')).toHaveCount(3);
  await expect(menue.locator('[data-export="png"]')).toBeEnabled();
  await page.keyboard.press('Escape');
  await expect(menue).toHaveCount(0);
  await expect(page.locator('[data-export-menue]')).toBeFocused();

  await page.getByRole('group', { name: 'Darstellung' }).getByRole('button', { name: 'Tabelle' }).click();
  await expect(page.locator('.aw-tabelle tfoot')).toContainText('Summe');
  await page.locator('[data-export-menue]').click();
  await expect(menue.locator('[data-export="png"]')).toBeDisabled();
  await expect(menue.locator('[data-export="png"]')).toContainText('Die Tabelle gibt es als CSV');
  await expect(menue.locator('[data-export="csv"]')).toBeEnabled();
});

test('Kopfleiste: Person steht in Buchungen im Filter-Menü und zeigt, wenn gefiltert wird', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=geld&reiter=buchungen');
  const knopf = page.locator('#kopf-kontext [data-kopf-filter]');
  await expect(knopf).toHaveText(/Person/);
  await expect(page.locator('#kopf-kontext select')).toHaveCount(1); // nur der Monat
  await knopf.click();
  await page.getByRole('dialog', { name: 'Filter: Person' }).getByLabel('Person').selectOption({ label: 'Lena' });
  await expect(knopf).toHaveText(/Lena/);
  await expect(knopf).toHaveClass(/kopf-filter--aktiv/);
});

for (const breite of [1440, 900]) {
  test.describe(`Bilder ${breite}`, () => {
    test.use({ viewport: { width: breite, height: 900 } });

    test(`System › Haushalt mit Modulen-${breite}`, async ({ page }) => {
      await oeffne(page, 'zustand=offen&seite=einstellungen&reiter=haushalt&module=energie');
      await page.locator('[data-module]').waitFor();
      await expect(page).toHaveScreenshot(`aufraeumen-haushalt-${breite}.png`, { fullPage: true });
    });

    test(`Start mit Bündeln-${breite}`, async ({ page }) => {
      await oeffne(page, 'zustand=offen&seite=start&szenario=viele');
      const liste = page.locator('[data-zu-erledigen]');
      await liste.getByRole('button', { name: 'Alle 15 zeigen' }).click();
      await liste.locator('[data-buendel="b:erfassen.auszug_fehlt"] .aufgabe__zeile').first().click();
      await page.mouse.move(2, 2);
      await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
      // Die aufgeklappte Liste ist höher als das Fenster: Beim Foto würde gerollt, und die feste
      // Kopfleiste läge je nach Rollstand über einem anderen Teil der Liste. Hohes Fenster, oben.
      const groesse = page.viewportSize();
      if (groesse) await page.setViewportSize({ width: groesse.width, height: 2400 });
      await page.evaluate(() => window.scrollTo(0, 0));
      await expect(liste).toHaveScreenshot(`aufraeumen-buendel-${breite}.png`);
    });

    test(`Auswertungen mit Hinweisen-${breite}`, async ({ page }) => {
      await oeffneSeite(page, 'auswertungen');
  // Einstieg ist „Ausgaben durchsehen“; hier geht es um die Ansicht mit Frage, Diagramm und Export.
  await page.locator('[data-ansicht="ausgaben_kategorie"]').click();
  await page.locator('[data-haupt-diagramm] > .aw-diagramm').waitFor();
      await page.locator('[data-hinweise-weitere]').click();
      await page.locator('.kennzahl [data-vorlaeufig]').first().click();
      await expect(page.locator('.aw-haupt')).toHaveScreenshot(`aufraeumen-auswertungen-${breite}.png`);
    });
  });
}

test.describe('Bild dunkel', () => {
  test.use({ colorScheme: 'dark' });
  test('Hinweise und Module dunkel', async ({ page }) => {
    await oeffne(page, 'zustand=offen&seite=einstellungen&reiter=haushalt&module=energie');
    await page.locator('[data-module]').waitFor();
    await expect(page).toHaveScreenshot('aufraeumen-haushalt-dunkel.png', { fullPage: true });
  });
});
