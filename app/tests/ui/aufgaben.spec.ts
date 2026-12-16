// AP4 · Zu erledigen, „+ Neu“, Einstellungen › Konten und Banken.
import { expect, test, type Page } from '@playwright/test';
import { oeffne, oeffneSeite, unterseite } from './hilfen';

async function oeffneKontenUndBanken(page: Page, zusatz = ''): Promise<void> {
  await oeffne(page, `zustand=offen&seite=einstellungen&reiter=konten-und-banken${zusatz}`);
  await page.locator('[data-konto-verwaltung]').first().waitFor();
  await page.evaluate(() => document.fonts.ready);
}

/** R1: Rückmeldungen unten rechts (teile/Meldungen). */
function meldung(page: Page) {
  return page.locator('.meldungen .meldung').last();
}

/** R1: „Verwalten“ im Konto-Dialog ist ein aufklappbarer Abschnitt. */
async function verwaltenOeffnen(page: Page) {
  const knopf = page.locator('[data-seitenpanel] [data-konto-verwalten] .abschnitt__knopf');
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
}

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

/** Merkt sich alle Sprünge (Fenster-Ereignis `hhb-springen`). */
async function spruengeMerken(page: Page) {
  await page.evaluate(() => {
    const w = window as unknown as { spruenge: unknown[] };
    w.spruenge = [];
    window.addEventListener('hhb-springen', (e) => w.spruenge.push((e as CustomEvent).detail));
  });
  return () => page.evaluate(() => (window as unknown as { spruenge: unknown[] }).spruenge);
}

/**
 * Nur für Aussehen und Bedienung: ersetzt die Liste „Zu erledigen“ der Vorschau durch acht
 * erfundene Aufgaben (wichtig, fällig, überfällig, mit und ohne Antworten).
 */
async function vieleAufgaben(page: Page) {
  await page.route('**/vorschau-daten.json', async (route) => {
    const antwort = await route.fetch();
    const daten = await antwort.json();
    const aufgabe = (id: number, felder: Record<string, unknown>) => ({
      id,
      art: 'test.beispiel',
      etikett: 'Rückfrage',
      ton: 'info',
      wichtig: false,
      titel: `Aufgabe ${id}`,
      text: 'Erfundener Erklärtext.',
      faellig: null,
      ueberfaellig: false,
      antworten: [
        { kennung: 'ja', text: 'Ja' },
        { kennung: 'nein', text: 'Nein' },
      ],
      sprung: null,
      ...felder,
    });
    daten.zu_erledigen = {
      titel: '8 Entscheidungen',
      anzahl: 8,
      wichtige: 1,
      sofort_sichtbar: 5,
      alle_zeigen: 'Alle 8 zeigen',
      leer: 'Noch nichts zu entscheiden.',
      aufgaben: [
        aufgabe(11, {
          etikett: 'Engpass',
          ton: 'wichtig',
          wichtig: true,
          titel: 'Girokonto Tom wird am 02.12. knapp',
          text: 'Vorschlag: rechtzeitig vom Gemeinschaftskonto umbuchen.',
          faellig: 'überfällig seit 28.11.',
          ueberfaellig: true,
          antworten: [{ kennung: 'vormerken', text: 'Umbuchung vormerken' }],
          sprung: { text: 'Konto ansehen', seite: 'geld', reiter: 'konten', id: 2 },
        }),
        aufgabe(12, {
          titel: 'Rechnung Druckerei Nordlicht – privat oder Betrieb?',
          faellig: 'bis 03.12.',
          antworten: [
            { kennung: 'betrieb', text: 'Betrieb Lena' },
            { kennung: 'privat', text: 'Privat' },
          ],
          sprung: { text: 'Dokument ansehen', seite: 'eingang', reiter: null, id: 7 },
        }),
        aufgabe(13, {
          etikett: 'Saldenprobe',
          ton: 'neutral',
          titel: 'Saldenprobe prüfen: Kontoauszug 11/2026',
          antworten: [],
        }),
        ...[14, 15, 16, 17, 18].map((id) => aufgabe(id, {})),
      ],
    };
    // Schritt 10 · A: jede Aufgabe ein eigener Punkt (kein Bündel), fünf sofort sichtbar.
    daten.zu_erledigen.einzeln = daten.zu_erledigen.aufgaben.length;
    daten.zu_erledigen.punkte = daten.zu_erledigen.aufgaben.map((a: { id: number; etikett: string; ton: string; titel: string; faellig: string | null; ueberfaellig: boolean }) => ({
      kennung: `a:${a.id}`,
      buendel: false,
      etikett: a.etikett,
      ton: a.ton,
      titel: a.titel,
      faellig: a.faellig,
      ueberfaellig: a.ueberfaellig,
      aufgaben: [a.id],
      sprung: null,
    }));
    await route.fulfill({ response: antwort, json: daten });
  });
}

test.describe('Bildvergleich AP4', () => {
  test('start-aufgaben', async ({ page }) => {
    await vieleAufgaben(page);
    await oeffneSeite(page, 'start');
    await page.locator('[data-aufgabe]').first().waitFor();
    await expect(page).toHaveScreenshot('start-aufgaben.png');
  });

  test('neu-buchung', async ({ page }) => {
    await oeffneSeite(page, 'start');
    await page.getByRole('button', { name: '+ Neu' }).click();
    await page.getByRole('dialog', { name: 'Neu anlegen' }).getByRole('button', { name: /^Buchung/ }).click();
    await page.getByLabel('Betrag').fill('12,50');
    await page.getByLabel('Gegenpartei').fill('Bäckerei Krume');
    await expect(page).toHaveScreenshot('neu-buchung.png');
  });

  test('konten-und-banken', async ({ page }) => {
    await oeffneKontenUndBanken(page);
    await page.locator('[data-konto-verwaltung]').nth(1).click();
    await page.locator('[data-seitenpanel]').waitFor();
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.mouse.move(700, 880);
    await expect(page).toHaveScreenshot('konten-und-banken.png');
  });
});

test('Zu erledigen: Ein-Klick-Antwort erledigt die Aufgabe, Zähler und Liste folgen', async ({ page }) => {
  await oeffneSeite(page, 'start');
  const karte = page.locator('[data-zu-erledigen]');
  const leiste = page.getByRole('navigation', { name: 'Bereiche' });
  // Der Beispielhaushalt hat mehrere offene Aufgaben (aus allen Bereichen); hier zählt nur der Unterschied.
  const vorher = Number(await leiste.locator('[data-zaehler="start"]').innerText());
  expect(vorher).toBeGreaterThan(0);
  // Seit Schritt 2 (P3: Wächter, Fristen) sind es mehr als sechs; die gesuchte kann hinter „Alle n zeigen“ stehen.
  // Erst nachsehen, wenn die Liste geladen ist – sonst gibt es den Knopf noch nicht.
  await karte.locator('[data-aufgabe]').first().waitFor();
  const alle = karte.getByRole('button', { name: /^Alle \d+ zeigen$/ });
  if ((await alle.count()) > 0) await alle.click();
  const zeile = karte.locator('[data-aufgabe]', { hasText: 'Kontoauszug für Girokonto Lena fehlt' });
  await expect(zeile.locator('.aufgabe__etikett')).toHaveText('Nachweis fehlt');
  // Zugeklappt steht nur die Zeile da; aufklappen zeigt Text und Knöpfe.
  await expect(zeile.getByRole('button', { name: 'Ist in Ordnung' })).toHaveCount(0);
  await zeile.locator('.aufgabe__zeile').click();
  await expect(zeile.locator('.aufgabe__zeile')).toHaveAttribute('aria-expanded', 'true');
  await expect(zeile.locator('.aufgabe__erklaerung')).toContainText('seit 30 Tagen kein Kontoauszug');

  await zeile.getByRole('button', { name: 'Ist in Ordnung' }).click();
  await expect(karte.locator('[data-meldung="gut"]')).toHaveText('Erledigt: Kontoauszug für Girokonto Lena fehlt');
  await expect(karte.getByText('Kontoauszug für Girokonto Lena fehlt', { exact: true })).toHaveCount(0);
  await expect(leiste.locator('[data-zaehler="start"]')).toHaveText(String(vorher - 1));
  // Der Fokus geht nicht verloren: er steht auf der nächsten Aufgabe (oder der Überschrift, wenn keine bleibt).
  await expect.poll(() => karte.evaluate((el) => el.contains(document.activeElement))).toBe(true);
});

test('Zu erledigen: Sprung-Knopf „→“ meldet Seite, Reiter und Eintrag', async ({ page }) => {
  await vieleAufgaben(page);
  await oeffneSeite(page, 'start');
  const spruenge = await spruengeMerken(page);
  await page.getByRole('button', { name: 'Konto ansehen' }).click();
  // Der Sprung wechselt die Seite und öffnet das Konto im Dialog; für den zweiten Sprung zurück zum Start.
  await page.locator('[data-seitenpanel]').waitFor();
  await page.keyboard.press('Escape');
  await page.getByRole('navigation', { name: 'Bereiche' }).getByRole('button', { name: /^Start/ }).click();
  // Die zweite Aufgabe ist zu; aufklappen, dann springen.
  await page.locator('[data-aufgabe="12"] .aufgabe__zeile').click();
  await page.getByRole('button', { name: 'Dokument ansehen' }).click();
  // Die Seitenleiste springt selbst auch (zurück zum Start); gezählt werden nur die Sprünge der Aufgaben.
  const ausAufgaben = ((await spruenge()) as { seite: string }[]).filter((s) => s.seite !== 'start');
  expect(ausAufgaben).toEqual([
    { seite: 'geld', reiter: 'konten', id: 2 },
    { seite: 'eingang', reiter: null, id: 7 },
  ]);
});

test('Zu erledigen: wichtig rot, Fälligkeit, höchstens fünf, dann „Alle n zeigen“', async ({ page }) => {
  await vieleAufgaben(page);
  await oeffneSeite(page, 'start');
  const karte = page.locator('[data-zu-erledigen]');
  await expect(karte.locator('[data-aufgabe]')).toHaveCount(5);
  await expect(karte.getByRole('heading', { level: 2 })).toHaveText('Was braucht Aufmerksamkeit? (8)');
  // Kompakt: anfangs ist nur die erste Aufgabe aufgeklappt.
  await expect(karte.locator('.aufgabe__zeile[aria-expanded="true"]')).toHaveCount(1);
  await expect(karte.locator('[data-aufgabe="11"] .aufgabe__zeile')).toHaveAttribute('aria-expanded', 'true');
  await expect(karte.locator('[data-aufgabe="11"]')).toContainText('Vorschlag: rechtzeitig vom Gemeinschaftskonto umbuchen.');
  await expect(karte.getByText('Erfundener Erklärtext.')).toHaveCount(0);
  await expect(karte.locator('.aufgabe__etikett--wichtig')).toHaveText('Achtung: Engpass');
  await expect(karte.locator('.aufgabe__faellig--vorbei')).toContainText('überfällig seit 28.11.');
  await expect(karte.getByText('bis 03.12.')).toBeVisible();
  // Rot ist der Zähler nur, weil eine wichtige Aufgabe dabei ist.
  await expect(page.locator('.leiste__zaehler--achtung')).toHaveText('8');

  await karte.getByRole('button', { name: 'Alle 8 zeigen' }).click();
  await expect(karte.locator('[data-aufgabe]')).toHaveCount(8);
  await karte.getByRole('button', { name: 'Weniger zeigen' }).click();
  await expect(karte.locator('[data-aufgabe]')).toHaveCount(5);

  // Ohne Antwortknöpfe: „Erledigt“.
  const ohne = karte.locator('[data-aufgabe="13"]');
  await ohne.locator('.aufgabe__zeile').click();
  await ohne.getByRole('button', { name: 'Erledigt' }).click();
  await expect(karte.locator('[data-aufgabe="13"]')).toHaveCount(0);
  await expect(karte.getByRole('heading', { level: 2 })).toHaveText('Was braucht Aufmerksamkeit? (7)');
  // Die Aufgabe, die jetzt an der Stelle steht, ist aufgeklappt und hat den Fokus.
  await expect(karte.locator('[data-aufgabe="14"] .aufgabe__zeile')).toHaveAttribute('aria-expanded', 'true');
  await expect(karte.locator('[data-aufgabe="14"] .aufgabe__zeile')).toBeFocused();
  // Zweimal geht nicht: die zweite Antwort auf dieselbe Aufgabe wird abgelehnt.
  const zweimal = await page.evaluate(
    `import('/src/api.ts').then(({ aufrufen }) =>
       aufrufen('aufgabe_beantworten', { id: 13, antwort: null }).then(() => 'angenommen', (f) => f.text))`,
  );
  expect(zweimal).toBe('Diese Aufgabe ist schon erledigt.');
});

test('Zu erledigen: nur zum Ansehen geöffnet – Antwort wird abgelehnt', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=start&nurlesen=1');
  const karte = page.locator('[data-zu-erledigen]');
  // Erst zählen, wenn die Liste geladen ist.
  await karte.locator('[data-aufgabe]').first().waitFor();
  const vorher = await karte.locator('[data-aufgabe]').count();
  await karte.locator('[data-aufgabe]', { hasText: 'Neue Lastschrift' }).locator('.aufgabe__zeile').click();
  await karte.getByRole('button', { name: 'Ist in Ordnung' }).first().click();
  await expect(karte.locator('[data-meldung="fehler"]')).toContainText('nur zum Ansehen');
  await expect(karte.locator('[data-aufgabe]')).toHaveCount(vorher);
});

test('Zu erledigen: viele Antworten – drei als Knopf, der Rest unter „Weitere …“', async ({ page }) => {
  await oeffneSeite(page, 'start');
  const karte = page.locator('[data-zu-erledigen]');
  await karte.getByRole('button', { name: /^Alle \d+ zeigen$/ }).click();
  const zeile = karte.locator('[data-aufgabe]', { hasText: 'Was ist das? Rechnung Druckerei Nordlicht.pdf' });
  await zeile.locator('.aufgabe__zeile').click();
  const gruppe = zeile.getByRole('group', { name: /^Entscheidung/ });
  await expect(gruppe.getByRole('button')).toHaveText(['Kontoauszug', 'Kassenbon', 'Rechnung', 'Weitere … ▾', 'Dokument ansehen →']);
  await gruppe.getByRole('button', { name: /^Weitere/ }).click();
  const menue = zeile.getByRole('menu', { name: 'Weitere Antworten' });
  await expect(menue.getByRole('menuitem')).toHaveText([
    'Garantieschein',
    'Vertrag oder Versicherung',
    'Steuerbeleg oder Bescheinigung',
    'Nebenkostenabrechnung',
    'Foto eines Zählerstands',
    'Sonstiges',
  ]);
  await expect(menue.getByRole('menuitem').first()).toBeFocused();
  // Esc schließt nur das Menü.
  await page.keyboard.press('Escape');
  await expect(menue).toHaveCount(0);
  await expect(gruppe.getByRole('button', { name: /^Weitere/ })).toBeFocused();
  await page.keyboard.press('Enter');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect(karte.locator('[data-meldung="gut"]')).toHaveText('Erledigt: Was ist das? Rechnung Druckerei Nordlicht.pdf');
});

test('+ Neu: Auswahl ohne „folgt“, Buchung per Tastatur, Esc schließt', async ({ page }) => {
  await oeffneSeite(page, 'start');
  await page.getByRole('button', { name: '+ Neu' }).click();
  const dialog = page.getByRole('dialog', { name: 'Neu anlegen' });
  await expect(dialog).toBeVisible();
  // Alle Kacheln führen zu einem Formular, keine steht auf „folgt“.
  for (const name of ['Planposten', 'Kauf', 'Vertrag', 'Zählerstand']) {
    await expect(dialog.getByRole('button', { name: new RegExp(`^${name}`) })).toBeEnabled();
  }
  await expect(dialog).not.toContainText('folgt');
  // Der Fokus steht auf „Buchung“; Enter wählt.
  await expect(dialog.getByRole('button', { name: /^Buchung/ })).toBeFocused();
  await page.keyboard.press('Enter');
  const formular = page.getByRole('dialog', { name: 'Neu: Buchung' });
  await expect(formular.getByLabel('Betrag')).toBeFocused();
  await expect(formular.getByLabel('Datum')).toHaveValue('30.11.2026');
  await expect(formular.getByLabel('Ausgabe')).toBeChecked();

  // Fehler aus dem Kern stehen am Formular.
  await formular.getByRole('button', { name: 'Buchung speichern' }).click();
  await expect(formular.getByText('Bitte einen Betrag eingeben.')).toBeVisible();

  await formular.getByLabel('Betrag').fill('12,50');
  await formular.getByLabel('Konto').selectOption({ label: 'Bargeld · Kasse zu Hause' });
  await formular.getByLabel('Gegenpartei').fill('Bäckerei Krume');
  await formular.getByLabel('Einnahme').check();
  await formular.getByLabel('Ausgabe').check();
  await formular.getByLabel('Gegenpartei').press('Enter');
  // R1: Gespeichert → Dialog zu, Meldung unten rechts.
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(meldung(page)).toContainText('Buchung');
  await expect(page.locator('.meldung--gut')).toBeVisible();
});

test('+ Neu: Vertrag, Planposten und Kauf öffnen die Formulare ihrer Bereiche, Zählerstand springt zu Energie', async ({ page }) => {
  await oeffneSeite(page, 'start');
  const waehlen = async (name: string) => {
    await page.getByRole('button', { name: '+ Neu' }).click();
    await page.getByRole('dialog', { name: 'Neu anlegen' }).getByRole('button', { name: new RegExp(`^${name}`) }).click();
  };

  await waehlen('Vertrag');
  const vertrag = page.locator('[data-neu-dialog="vertrag"]');
  await expect(vertrag.locator('[data-vertrag-feld="name"]')).toBeVisible();
  await expect(vertrag.locator('[data-vertrag-feld="gruppe"] option:checked')).toHaveText('Passend zur Art');
  await expect(vertrag.locator('.knopf--haupt')).toHaveCount(1);
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await waehlen('Planposten');
  const posten = page.locator('[data-neu-dialog="planposten"]');
  await expect(posten.locator('form')).toBeVisible();
  await expect(posten.locator('.knopf--haupt')).toHaveCount(1);
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await waehlen('Kauf');
  const kauf = page.getByRole('dialog', { name: 'Neu: Kauf' });
  await expect(kauf.locator('form')).toBeVisible();
  await expect(kauf.locator('.knopf--haupt')).toHaveCount(1);
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await waehlen('Zählerstand');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page).toHaveURL(/seite=besitz/);
  await expect(page).toHaveURL(/reiter=energie/);
});

test('+ Neu: Umbuchung schlägt Bargeld als Ziel vor und prüft gleiche Konten', async ({ page }) => {
  await oeffneSeite(page, 'start');
  await page.getByRole('button', { name: '+ Neu' }).click();
  await page.getByRole('button', { name: /^Umbuchung \/ Bargeld abheben/ }).click();
  const formular = page.getByRole('dialog', { name: 'Neu: Umbuchung / Bargeld abheben' });
  await expect(formular.getByLabel('Auf Konto')).toHaveValue(
    await formular.getByLabel('Auf Konto').locator('option', { hasText: 'Bargeld' }).getAttribute('value') ?? '',
  );
  await expect(formular.getByLabel('Zweck')).toHaveAttribute('placeholder', 'Bargeld abgehoben');
  await formular.getByLabel('Betrag').fill('200');
  await formular.getByLabel('Auf Konto').selectOption({ index: 0 });
  await formular.getByRole('button', { name: 'Umbuchung speichern' }).click();
  await expect(formular.locator('[data-meldung="fehler"]')).toContainText('dasselbe Konto');
  await formular.getByLabel('Auf Konto').selectOption({ label: 'Bargeld · Kasse zu Hause' });
  // „Zurück“ führt zur Auswahl, die Eingaben bleiben beim erneuten Wählen nicht erhalten.
  await formular.getByRole('button', { name: 'Zurück' }).click();
  await expect(page.getByRole('dialog', { name: 'Neu anlegen' })).toBeVisible();
  await page.getByRole('button', { name: /^Umbuchung \/ Bargeld abheben/ }).click();
  await formular.getByLabel('Betrag').fill('200');
  await formular.getByLabel('Auf Konto').selectOption({ label: 'Bargeld · Kasse zu Hause' });
  await formular.getByRole('button', { name: 'Umbuchung speichern' }).click();
  // R1: Gespeichert → Dialog zu, Meldung unten rechts.
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.locator('.meldung--gut')).toBeVisible();
});

test('+ Neu › Konto legt ein Konto an, das in Konten und Banken erscheint', async ({ page }) => {
  await oeffneSeite(page, 'start');
  await page.getByRole('button', { name: '+ Neu' }).click();
  await page.getByRole('dialog', { name: 'Neu anlegen' }).getByRole('button', { name: /^Konto/ }).click();
  const formular = page.getByRole('dialog', { name: 'Neu: Konto' });
  await formular.getByRole('button', { name: 'Konto anlegen' }).click();
  await expect(formular.getByRole('alert')).toHaveText('Das Konto braucht einen Namen.');
  await formular.getByLabel('Name').fill('Urlaubskasse');
  await formular.getByLabel('Art').selectOption('bargeld');
  await formular.getByLabel('Zugang').selectOption('von_hand');
  await formular.getByRole('button', { name: 'Konto anlegen' }).click();
  // R1: Dialog zu, Meldung mit „Ansehen →“; nie in einen anderen Dialog weiterspringen.
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(meldung(page)).toContainText('Konto „Urlaubskasse“ angelegt.');

  // „Ansehen →“ führt zu System › Konten und Banken und öffnet das neue Konto.
  await meldung(page).getByRole('button', { name: 'Ansehen →' }).click();
  await expect(unterseite(page, 'Konten und Banken')).toHaveAttribute('aria-current', 'page');
  await expect(page.locator('[data-seitenpanel] h2')).toHaveText('Urlaubskasse ändern');
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-konto-verwaltung]').filter({ hasText: 'Urlaubskasse' })).toBeVisible();
});

test('Konten und Banken: Liste, Ändern im Seitenpanel, Rückfrage beim Anfangssaldo', async ({ page }) => {
  await oeffneKontenUndBanken(page);
  const zeilen = page.locator('[data-konto-verwaltung]');
  await expect(zeilen).toHaveCount(6);
  await expect(zeilen.first()).toContainText('DE00 2505 0180 0000 1111 01');
  await expect(page.locator('.knopf--haupt:visible')).toHaveCount(1);

  await zeilen.first().click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Gemeinschaftskonto ändern');
  await expect(panel.getByLabel('Anfangssaldo')).toHaveValue('1.655,20');
  await expect(panel.locator('[data-hinweis="abruf-folgt"]')).toHaveCount(0);
  // Die Liste bleibt sichtbar.
  await expect(zeilen.first()).toBeVisible();

  await panel.getByLabel('Anfangssaldo').fill('1.700,00');
  await panel.getByRole('button', { name: 'Änderungen speichern' }).click();
  const frage = page.getByRole('dialog', { name: 'Kontostände ändern sich' });
  await expect(frage).toContainText('von 1.655,20 € auf 1.700,00 €');
  // Esc bricht nur die Rückfrage ab, das Panel bleibt.
  await page.keyboard.press('Escape');
  await expect(frage).toHaveCount(0);
  await expect(panel).toBeVisible();
  await panel.getByRole('button', { name: 'Änderungen speichern' }).click();
  await frage.getByRole('button', { name: 'Trotzdem speichern' }).click();
  // R1: gespeichert → Dialog zu, Meldung.
  await expect(panel).toHaveCount(0);
  await expect(meldung(page)).toContainText('Konto „Gemeinschaftskonto“ geändert.');

  // Konto mit Buchungen: auflösen nur bei Stand 0, löschen gar nicht. Der Fehler steht im Dialog.
  await zeilen.first().click();
  await verwaltenOeffnen(page);
  await expect(panel.getByRole('button', { name: 'Konto löschen' })).toHaveCount(0);
  await panel.getByRole('button', { name: 'Konto auflösen' }).click();
  await page.locator('[data-rueckfrage]').getByRole('button', { name: 'Auflösen', exact: true }).click();
  await expect(panel.locator('[data-meldung="fehler"]')).toContainText('Erst den Rest umbuchen');
  await expect(panel).toBeVisible();
});

test('Konten und Banken: neues Konto anlegen, verschieben, auflösen, löschen', async ({ page }) => {
  await oeffneKontenUndBanken(page);
  await page.getByRole('button', { name: 'Konto hinzufügen' }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Neues Konto');
  await panel.getByLabel('Name').fill('Sparbuch Kinder');
  // Schritt 6: Zugänge sind Kontoauszüge, Exporte und von Hand – kein direkter Abruf bei der Bank.
  await expect(panel.getByLabel('Zugang').locator('option')).toHaveText([
    'nur Kontoauszüge',
    'Import aus App (CSV)',
    'von Hand',
  ]);
  await panel.getByLabel('Zugang').selectOption('import');
  await expect(panel.locator('#' + (await panel.getByLabel('Zugang').getAttribute('aria-describedby')))).toContainText(
    'Exporte aus Bank oder Finanz-App',
  );
  await expect(panel.locator('[data-hinweis="abruf-folgt"]')).toHaveCount(0);
  await panel.getByRole('button', { name: 'Konto anlegen' }).click();
  // R1: Dialog zu, Meldung; „Ansehen →“ öffnet das neue Konto (statt von selbst „ändern“ zu öffnen).
  await expect(panel).toHaveCount(0);
  await expect(meldung(page)).toContainText('Konto „Sparbuch Kinder“ angelegt.');
  await meldung(page).getByRole('button', { name: 'Ansehen →' }).click();
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Sparbuch Kinder ändern');
  // Gespeichert mit dem gewählten Zugang; unter den Feldern steht nur „Verwalten“ (zu).
  await expect(panel.getByLabel('Zugang')).toHaveValue('import');
  await expect(panel.locator('.konto-panel__abschnitte > .abschnitt')).toHaveCount(1);
  await expect(panel.locator('[data-konto-verwalten] .abschnitt__knopf')).toHaveAttribute('aria-expanded', 'false');

  const zeilen = page.locator('[data-konto-verwaltung]');
  await expect(zeilen).toHaveCount(7);
  await verwaltenOeffnen(page);
  await panel.getByRole('button', { name: 'Nach oben' }).click();
  await expect(zeilen.nth(5)).toContainText('Sparbuch Kinder');
  await expect(panel.getByRole('button', { name: 'Nach unten' })).toBeEnabled();

  await panel.getByRole('button', { name: 'Konto auflösen' }).click();
  await page.locator('[data-rueckfrage]').getByRole('button', { name: 'Auflösen', exact: true }).click();
  await expect(panel).toHaveCount(0);
  await expect(page.locator('.kontoliste__abschnitt')).toBeVisible();
  await expect(zeilen.last()).toContainText('aufgelöst');
  await zeilen.last().click();
  await verwaltenOeffnen(page);
  await panel.getByRole('button', { name: 'Wieder in Gebrauch nehmen' }).click();
  await expect(page.locator('.kontoliste__abschnitt')).toHaveCount(0);

  await zeilen.filter({ hasText: 'Sparbuch Kinder' }).click();
  await verwaltenOeffnen(page);
  await panel.getByRole('button', { name: 'Konto löschen' }).click();
  await page.locator('[data-rueckfrage]').getByRole('button', { name: 'Löschen', exact: true }).click();
  await expect(zeilen).toHaveCount(6);
  await expect(panel).toHaveCount(0);
  await expect(meldung(page)).toContainText('gelöscht');
});

test('Konten und Banken: Tastatur – Enter öffnet, Esc schließt, Fokus zurück; Sprung öffnet Konto', async ({
  page,
}) => {
  await oeffneKontenUndBanken(page);
  const zeile = page.locator('[data-konto-verwaltung]').nth(2);
  await zeile.focus();
  await page.keyboard.press('Enter');
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Girokonto Lena ändern');
  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);
  await expect(zeile).toBeFocused();

  // Sprung aus „Zu erledigen“ (z. B. „IBAN eintragen“) öffnet das Konto im Panel.
  await page.evaluate(() =>
    window.dispatchEvent(
      new CustomEvent('hhb-springen', { detail: { seite: 'einstellungen', reiter: 'konten-und-banken', id: 5 } }),
    ),
  );
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Kreditkarte ändern');

  // Auch über die Adresse.
  await oeffneKontenUndBanken(page, '&id=4');
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Tagesgeld ändern');
});

test('AP4 bei 900 px Breite: nichts läuft seitlich über, Zähler bleibt sichtbar', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 800 });
  await oeffneSeite(page, 'start');
  // Im schmalen Fenster liegt die Seitenleiste hinter ☰; der Zähler steht dort.
  await page.getByRole('button', { name: 'Menü ausklappen' }).click();
  await expect(page.locator('[data-zaehler="start"]')).toBeVisible();
  await page.getByRole('button', { name: 'Menü einklappen' }).click();
  await ohneUeberlauf(page, 'start');
  await page.getByRole('button', { name: '+ Neu' }).click();
  await page.getByRole('dialog', { name: 'Neu anlegen' }).getByRole('button', { name: /^Buchung/ }).click();
  await ohneUeberlauf(page, 'neu buchung');
  await page.keyboard.press('Escape');

  await oeffneKontenUndBanken(page);
  await ohneUeberlauf(page, 'konten und banken');
  await page.locator('[data-konto-verwaltung]').first().click();
  await page.locator('[data-seitenpanel]').waitFor();
  await ohneUeberlauf(page, 'konten und banken mit Panel');
});

test('AP4: keine Textlinks, höchstens ein roter Hauptknopf', async ({ page }) => {
  await oeffneKontenUndBanken(page);
  // Je Seite und je Dialog höchstens ein roter Hauptknopf (AGENTS.md › Gestaltung).
  expect(await page.locator('main .knopf--haupt:visible').count()).toBeLessThanOrEqual(1);
  await page.locator('[data-konto-verwaltung]').first().click();
  expect(await page.locator('a').count()).toBe(0);
  expect(await page.locator('dialog[open] .knopf--haupt:visible').count()).toBeLessThanOrEqual(1);
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: '+ Neu' }).click();
  expect(await page.locator('dialog[open] .knopf--haupt:visible').count()).toBeLessThanOrEqual(1);
});
