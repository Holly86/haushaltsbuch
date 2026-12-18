import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffne } from './hilfen';

// Schritt 10 · B2a · Drill-down „Ausgaben durchsehen“, Zeitraum im Monatsdiagramm wählen,
// Aktionsmenü, „Erklären lassen“. Daten: vorschau-daten.json › drill (Beispielhaushalt; mit
// `&szenario=vorjahr` elf Monate und ein erfundenes Vorjahr). Die Vorschau rechnet nichts.

const MOBILITAET = '[data-drill-zeile="kategorie:10"]';

async function durchsehen(page: Page, angaben = '', breite = 1440, thema: 'light' | 'dark' = 'light'): Promise<void> {
  await page.setViewportSize({ width: breite, height: 1000 });
  await page.emulateMedia({ colorScheme: thema });
  await oeffne(page, `zustand=offen&seite=auswertungen${angaben}`);
  await page.locator('[data-ansicht="durchsehen"]').click();
  await page.locator('[data-durchsehen][aria-busy="false"]').waitFor();
}

/** Betrag „−1.234,56 €“ → Cent (nur zum Vergleichen in Tests; die Oberfläche rechnet nie). */
function cent(text: string): number {
  const zahl = text.replace(/[^\d,−-]/g, '').replace(',', '');
  return (text.includes('−') || text.includes('-') ? -1 : 1) * Number(zahl.replace(/[−-]/g, ''));
}

async function summeDerZeilen(page: Page): Promise<number> {
  const texte = await page.locator('[data-drill-ebene] .ds-zeile__wert').allInnerTexts();
  return texte.map(cent).reduce((a, b) => a + b, 0);
}

async function summe(page: Page): Promise<number> {
  return cent(await page.locator('[data-drill-summe]').innerText());
}

test('Bereich → Unterbereich → Gegenpartei → Buchungen: jede Ebene geht in der Summe auf', async ({ page }) => {
  await durchsehen(page);
  await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'bereich');
  await expect(page.getByRole('navigation', { name: 'Weg' })).toContainText('Alle Ausgaben');
  expect(await summeDerZeilen(page)).toBe(await summe(page));
  // Gleiche Zahl = gleicher Wert: jede Kennzahl der Seite steht überall mit demselben Text.
  for (const [name, texte] of Object.entries(await kennzahlen(page))) expect(new Set(texte).size, name).toBe(1);

  // Hinein in „Mobilität“: Die Summe oben ist der Wert der Zeile.
  const zeile = page.locator(MOBILITAET);
  const wert = await zeile.locator('.ds-zeile__wert').innerText();
  await zeile.click();
  await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'unterbereich');
  await expect(page.locator('[data-drill-summe]')).toHaveText(wert);
  await expect(page.getByRole('navigation', { name: 'Weg' }).locator('[aria-current="location"]')).toHaveText('Mobilität');
  expect(await summeDerZeilen(page)).toBe(await summe(page));

  // Weiter bis zur Gegenpartei und zu den Buchungen.
  await page.locator('[data-drill-zeile]').first().click();
  await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'gegenpartei');
  expect(await summeDerZeilen(page)).toBe(await summe(page));
  await page.locator('[data-drill-zeile]').first().click();
  await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'buchungen');
  const betraege = await page.locator('.ds-buchungen tbody td.rechts').allInnerTexts();
  expect(betraege.length).toBeGreaterThan(1);
  expect(betraege.map(cent).reduce((a, b) => a + b, 0)).toBe(await summe(page));

  // Klick auf eine Buchung öffnet den Buchungsdialog; Esc schließt nur ihn.
  await page.locator('.ds-buchungen [data-buchung]').first().click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText('Tankstelle Nord');
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'buchungen');

  // Brotkrumen springen zurück – gleich bis ganz nach oben.
  await page.locator('[data-krume="0"]').click();
  await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'bereich');
  await expect(page.locator('[data-drill-zurueck]')).toHaveCount(0);
});

test('Tastatur: Eingabe führt hinein, Esc eine Ebene zurück, der Fokus bleibt in der Liste', async ({ page }) => {
  await durchsehen(page);
  await page.locator(MOBILITAET).focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'unterbereich');
  // Der Fokus steht auf der ersten Zeile der neuen Ebene.
  await expect(page.locator('[data-drill-zeile]').first()).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'gegenpartei');
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'unterbereich');
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'bereich');
  await expect(page.locator('[data-drill-zeile]').first()).toBeFocused();
  // Ganz oben tut Esc nichts.
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'bereich');
  // Der Knopf „Eine Ebene zurück“ nennt sein Kürzel.
  await page.locator(MOBILITAET).click();
  await expect(page.locator('[data-drill-zurueck]')).toContainText('Esc');
  await page.locator('[data-drill-zurueck]').click();
  await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'bereich');
});

test('Aktionsmenü: „…“ und Rechtsklick, Tastatur, Klick daneben; Budget nur am Bereich, Regel nur an der Gegenpartei', async ({ page }) => {
  await durchsehen(page);
  const menue = page.getByRole('menu');
  // „…“ öffnet; Pfeile wandern; Esc schließt und gibt den Fokus zurück.
  const mehr = page.locator('[data-drill-mehr="kategorie:10"]');
  await mehr.focus();
  await page.keyboard.press('Enter');
  await expect(menue).toBeVisible();
  await expect(menue.getByRole('menuitem')).toHaveText(['Buchungen zeigen', 'Budget festlegen …', 'Wie gerechnet?', 'Erklären lassen']);
  await expect(menue.getByRole('menuitem').first()).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(menue.getByRole('menuitem').nth(1)).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(menue).toHaveCount(0);
  await expect(mehr).toBeFocused();
  await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'bereich');

  // Rechtsklick auf die Zeile öffnet dasselbe Menü; ein Klick daneben schließt es.
  await page.locator(MOBILITAET).click({ button: 'right' });
  await expect(menue).toBeVisible();
  await page.locator('h1').click();
  await expect(menue).toHaveCount(0);

  // „Wie gerechnet?“ zeigt den Rechenweg der Zeile.
  await mehr.click();
  await menue.getByRole('menuitem', { name: 'Wie gerechnet?' }).click();
  await expect(page.getByRole('dialog')).toContainText('wie gerechnet?');
  await page.keyboard.press('Escape');

  // „Buchungen zeigen“ auf einem Bereich: gleich die Liste.
  await mehr.click();
  await menue.getByRole('menuitem', { name: 'Buchungen zeigen' }).click();
  await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'buchungen');
  await expect(page.getByRole('navigation', { name: 'Weg' })).toContainText('Buchungen');
  // Esc geht den Weg zurück, wie ihn die Brotkrumen zeigen: erst zum Bereich, dann nach oben.
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'unterbereich');
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'bereich');

  // „ohne Kategorie“ hat kein Budget.
  await page.locator('[data-drill-mehr="kategorie:ohne"]').click();
  await expect(menue.getByRole('menuitem', { name: /Budget/ })).toHaveCount(0);
  await page.keyboard.press('Escape');

  // Bei der Gegenpartei: „Regel anlegen“ statt „Budget festlegen“ – vorbelegt mit ihrem Namen.
  await page.locator(MOBILITAET).click();
  await page.locator('[data-drill-zeile]').first().click();
  await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'gegenpartei');
  await page.locator('[data-drill-mehr]').first().click();
  await expect(menue.getByRole('menuitem')).toHaveText(['Buchungen zeigen', 'Regel anlegen …', 'Wie gerechnet?', 'Erklären lassen']);
  await menue.getByRole('menuitem', { name: 'Regel anlegen …' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('Vorbelegt aus der Auswertung');
  await expect(dialog.locator('input[value="Tankstelle Nord"]')).toBeVisible();
  await expect(dialog.locator('.knopf--haupt')).toHaveCount(1);
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
});

test('„Budget festlegen“ aus dem Menü: Vorschau, Übernehmen, Meldung mit „Rückgängig“', async ({ page }) => {
  await durchsehen(page);
  await page.locator(MOBILITAET).click({ button: 'right' });
  await page.getByRole('menu').getByRole('menuitem', { name: 'Budget festlegen …' }).click();
  const dialog = page.locator('[data-budget-dialog]');
  await expect(dialog).toContainText('Neues Budget für Mobilität');
  await expect(dialog.locator('.knopf--haupt')).toHaveCount(1);
  const betrag = dialog.locator('[data-budget-betrag]');
  const vorschlag = await betrag.innerText();
  // Pfeiltaste verschiebt die Linie – nur als Vorschau.
  await dialog.locator('[data-budget-schieber]').focus();
  await page.keyboard.press('ArrowRight');
  await expect(betrag).not.toHaveText(vorschlag);
  await expect(dialog.locator('[data-budget-wirkung]')).toContainText('Noch frei bis Monatsende');
  await expect(dialog.locator('[data-budget-wirkung]')).toContainText('Übrig laut Plan');
  // Zurücksetzen stellt den Vorschlag wieder her.
  await dialog.locator('[data-budget-zuruecksetzen]').click();
  await expect(betrag).toHaveText(vorschlag);
  await dialog.locator('[data-budget-uebernehmen]').click();
  await expect(dialog).toHaveCount(0);
  const meldung = page.locator('[data-meldung-art]').last();
  await expect(meldung).toContainText('Budget Mobilität angelegt');
  await meldung.getByRole('button', { name: 'Rückgängig' }).click();
  await expect(page.locator('[data-meldung-art]').last()).toContainText('Zurückgenommen');
});

test.describe('Zeitraum im Monatsdiagramm', () => {
  const monat = (m: string) => `[data-monat="2026-${m}"]`;

  test('Ziehen mit der Maus filtert alles darunter; „Ganzen Zeitraum zeigen“ hebt auf', async ({ page }) => {
    await durchsehen(page, '&szenario=vorjahr');
    await expect(page.locator('[data-monatswahl-hinweis]')).toContainText('Ziehen wählt einen Zeitraum');
    await expect(page.locator('[data-monat]')).toHaveCount(11);
    const ganz = await page.locator('[data-drill-summe]').innerText();
    const a = (await page.locator(monat('03')).boundingBox())!;
    const b = (await page.locator(monat('06')).boundingBox())!;
    await page.mouse.move(a.x + a.width / 2, a.y + a.height / 2);
    await page.mouse.down();
    await page.mouse.move(a.x + a.width * 1.6, a.y + a.height / 2, { steps: 3 });
    // Schon beim Ziehen ist der Abschnitt hervorgehoben.
    await expect(page.locator(monat('04'))).toHaveAttribute('aria-pressed', 'true');
    await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2, { steps: 3 });
    await page.mouse.up();
    await expect(page.locator('[data-abschnitt]')).toHaveText('März bis Juni 2026');
    await expect(page.locator('[data-drill-summe]')).not.toHaveText(ganz);
    for (const m of ['03', '04', '05', '06']) await expect(page.locator(monat(m))).toHaveAttribute('aria-pressed', 'true');
    for (const m of ['02', '07']) await expect(page.locator(monat(m))).toHaveAttribute('aria-pressed', 'false');
    await expect(page.locator('[data-drill-ebene] h3')).toContainText('März bis Juni 2026');
    expect(await summeDerZeilen(page)).toBe(await summe(page));
    // Die Summe des Abschnitts ist die Summe seiner Monate.
    const saeulen = await page.locator('[data-monat][aria-pressed="true"] .ds-monat__schild').allTextContents();
    expect(saeulen.map(cent).reduce((x, y) => x + y, 0)).toBe(await summe(page));
    await page.locator('[data-abschnitt-aufheben]').click();
    await expect(page.locator('[data-abschnitt]')).toHaveCount(0);
    await expect(page.locator('[data-drill-summe]')).toHaveText(ganz);
  });

  test('Fadenkreuz zeigt den Wert; Klick wählt einen Monat, Umschalt + Klick erweitert, noch ein Klick hebt auf', async ({ page }) => {
    await durchsehen(page, '&szenario=vorjahr');
    await page.locator(monat('05')).hover();
    await expect(page.locator('.ds-monate__linie')).toBeVisible();
    await expect(page.locator(`${monat('05')} .ds-monat__schild`)).toHaveCSS('opacity', '1');
    await expect(page.locator(`${monat('05')} .ds-monat__schild`)).toHaveText(/^−[\d.]+,\d\d €$/);
    await page.locator(monat('05')).click();
    await expect(page.locator('[data-abschnitt]')).toHaveText('Mai 2026');
    // Ein Monat gewählt: Die Summe ist die Säule (gleiche Zahl, gleicher Name).
    await expect(page.locator('[data-drill-summe]')).toHaveText(await page.locator(`${monat('05')} .ds-monat__schild`).innerText());
    for (const [name, texte] of Object.entries(await kennzahlen(page))) expect(new Set(texte).size, name).toBe(1);
    await page.locator(monat('08')).click({ modifiers: ['Shift'] });
    await expect(page.locator('[data-abschnitt]')).toHaveText('Mai bis August 2026');
    await page.locator(monat('05')).click();
    await expect(page.locator('[data-abschnitt]')).toHaveText('Mai 2026');
    await page.locator(monat('05')).click();
    await expect(page.locator('[data-abschnitt]')).toHaveCount(0);
  });

  test('Tastatur: Pfeile bewegen, Eingabe wählt, Umschalt + Pfeil erweitert, Esc hebt auf', async ({ page }) => {
    await durchsehen(page, '&szenario=vorjahr');
    // Ein Tab-Halt für das ganze Diagramm.
    await expect(page.locator('[data-monat][tabindex="0"]')).toHaveCount(1);
    await page.locator(monat('01')).focus();
    await page.keyboard.press('ArrowRight');
    await page.keyboard.press('ArrowRight');
    await expect(page.locator(monat('03'))).toBeFocused();
    await expect(page.locator('[data-abschnitt]')).toHaveCount(0);
    await page.keyboard.press('Enter');
    await expect(page.locator('[data-abschnitt]')).toHaveText('März 2026');
    await expect(page.locator(monat('03'))).toBeFocused();
    await page.keyboard.press('Shift+ArrowRight');
    await page.keyboard.press('Shift+ArrowRight');
    await expect(page.locator('[data-abschnitt]')).toHaveText('März bis Mai 2026');
    await expect(page.locator(monat('05'))).toBeFocused();
    await page.keyboard.press('Shift+ArrowLeft');
    await expect(page.locator('[data-abschnitt]')).toHaveText('März bis April 2026');
    // Esc hebt die Auswahl auf – und geht nicht zugleich eine Ebene zurück.
    await page.locator(monat('04')).focus();
    await page.keyboard.press('Escape');
    await expect(page.locator('[data-abschnitt]')).toHaveCount(0);
    await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'bereich');
    await page.keyboard.press('End');
    await expect(page.locator(monat('11'))).toBeFocused();
  });

  test('Touch: Antippen setzt den Anfang, das zweite Antippen das Ende', async ({ browser }) => {
    const kontext = await browser.newContext({ hasTouch: true, viewport: { width: 1000, height: 900 }, locale: 'de-DE', reducedMotion: 'reduce' });
    const page = await kontext.newPage();
    await oeffne(page, 'zustand=offen&seite=auswertungen&szenario=vorjahr');
    await page.locator('[data-ansicht="durchsehen"]').tap();
    await page.locator('[data-durchsehen][aria-busy="false"]').waitFor();
    await page.locator(monat('02')).tap();
    await expect(page.locator('[data-abschnitt]')).toHaveText('Februar 2026');
    await page.locator(monat('04')).tap();
    await expect(page.locator('[data-abschnitt]')).toHaveText('Februar bis April 2026');
    await kontext.close();
  });

  test('Rechtsklick auf einen Monat: Buchungen zeigen', async ({ page }) => {
    await durchsehen(page);
    await page.locator(monat('11')).click({ button: 'right' });
    const menue = page.getByRole('menu', { name: 'Aktionen für November 2026' });
    await expect(menue.getByRole('menuitem')).toHaveText(['Buchungen zeigen', 'Nur November 2026 zeigen', 'Wie gerechnet?', 'Erklären lassen']);
    await menue.getByRole('menuitem', { name: 'Buchungen zeigen' }).click();
    await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'buchungen');
    await expect(page.locator('[data-abschnitt]')).toHaveText('November 2026');
    await expect(page.locator('.ds-buchungen tbody tr').first()).toContainText('.11.2026');
  });
});

test('Vergleich: Vorjahr mit Marke und Prozent; ohne Daten ein ehrlicher Satz; Durchschnitt nur ganz oben', async ({ page }) => {
  await durchsehen(page, '&szenario=vorjahr');
  await page.locator('[data-vergleich="vorjahr"]').click();
  await expect(page.locator('[data-vergleich="vorjahr"]')).toHaveAttribute('aria-pressed', 'true');
  // Die Konten beginnen am 30.09.2025: Für das ganze Jahr wäre das Vorjahr unvollständig – kein
  // Vergleich der Zeilen, aber Oktober und November tragen ihre Marke.
  await expect(page.locator('[data-vergleich-text]')).toContainText('wäre das Vorjahr unvollständig');
  await expect(page.locator('[data-drill-vergleich]')).toHaveCount(0);
  await expect(page.locator('[data-monat="2026-10"] [data-vergleich-marke]')).toHaveCount(1);
  await expect(page.locator('[data-monat="2026-09"] [data-vergleich-marke]')).toHaveCount(0);
  // Ein Abschnitt aus Monaten mit vollständigem Vorjahr lässt sich vergleichen.
  await page.locator('[data-monat="2026-10"]').click();
  await page.locator('[data-monat="2026-11"]').click({ modifiers: ['Shift'] });
  await expect(page.locator('[data-vergleich-text]')).toContainText('Verglichen mit');
  await expect(page.locator('[data-drill-vergleich]').first()).toHaveText(/^([+−]\d+ %|±0 %|neu|–)$/);
  await expect(page.locator('[data-drill-ebene] [data-vergleich-marke]').first()).toBeVisible();
  await expect(page.locator('[data-drill-summe-vergleich]')).toContainText('Vorjahr');
  // Auf der obersten Ebene gibt es auch den Durchschnittshaushalt, darunter nicht.
  await expect(page.locator('[data-vergleich="durchschnitt"]')).toBeVisible();
  await page.locator('[data-abschnitt-aufheben]').click();
  await expect(page.locator('[data-abschnitt]')).toHaveCount(0);
  await page.locator('[data-drill-zeile]').first().click();
  await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'unterbereich');
  await expect(page.locator('[data-vergleich="durchschnitt"]')).toHaveCount(0);
  await expect(page.locator('[data-vergleich="vorjahr"]')).toHaveAttribute('aria-pressed', 'true');

  // Beispielhaushalt ohne Vorjahr: keine erfundenen Werte.
  await durchsehen(page);
  await page.locator('[data-vergleich="vorjahr"]').click();
  await expect(page.locator('[data-vergleich-text]')).toContainText('gibt es keine Daten');
  await expect(page.locator('[data-vergleich-marke]')).toHaveCount(0);
});

test.describe('Erklären lassen', () => {
  test('ohne KI: Belege und fester Satz, Belege springen in die Buchung und in die Ebene', async ({ page }) => {
    await durchsehen(page);
    await page.locator('[data-drill-mehr="kategorie:10"]').click();
    await page.getByRole('menu').getByRole('menuitem', { name: 'Erklären lassen' }).click();
    const leiste = page.locator('[data-erklaeren]');
    await expect(leiste).toBeVisible();
    await expect(leiste).toContainText('Mobilität erklären');
    await expect(leiste.locator('[data-erklaeren-text]')).toHaveAttribute('data-von-ki', 'nein');
    await expect(leiste.locator('[data-erklaeren-text]')).toContainText('Mobilität:');
    await expect(leiste.locator('[data-erklaeren-quelle]')).toHaveText('Zahlen und Satz vom Programm – ohne KI.');
    await expect(leiste.locator('[data-erklaeren-schritte] li')).toHaveCount(3);
    await expect(leiste.locator('[data-erklaeren-schritte] [data-zustand="fertig"]')).toHaveCount(1);
    await expect(leiste).toContainText('Größte Buchungen');
    // Die Leiste liegt am rechten Rand, über die ganze Höhe.
    const r = (await leiste.boundingBox())!;
    expect(Math.round(r.x + r.width)).toBe(1440);
    expect(Math.round(r.height)).toBe(1000);
    // Fokus bleibt in der Leiste (Tab läuft nicht in die Seite dahinter).
    for (let i = 0; i < 12; i += 1) {
      await page.keyboard.press('Tab');
      // (Zwischendurch darf der Fokus beim Browser selbst liegen – nie aber auf der Seite dahinter.)
      expect(await page.evaluate(() => document.activeElement === document.body || Boolean(document.activeElement?.closest('[data-erklaeren]')))).toBe(true);
    }
    // Beleg „Buchung“ öffnet den Buchungsdialog über der Leiste; Esc schließt nur ihn.
    await leiste.locator('[data-beleg="buchung"]').first().click();
    await expect(page.getByRole('dialog').filter({ hasText: 'Tankstelle Nord' }).last()).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(leiste).toBeVisible();
    // Beleg „Teil“ springt in die Ebene und schließt die Leiste.
    await leiste.locator('[data-beleg="teil"]').first().click();
    await expect(leiste).toHaveCount(0);
    await expect(page.getByRole('navigation', { name: 'Weg' })).toContainText('Tanken');
    // Esc schließt die Leiste und der Fokus kehrt zum Auslöser zurück.
    await page.locator('[data-drill-erklaeren]').click();
    await expect(leiste).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(leiste).toHaveCount(0);
    await expect(page.locator('[data-drill-erklaeren]')).toBeFocused();
  });

  test('mit KI (nachgespielt): Schritte laufen, Text der KI mit „Zahlen vom Programm, Text von der KI“', async ({ page }) => {
    await durchsehen(page, '&ki=1&ki_ms=1200');
    await page.locator('[data-drill-mehr="kategorie:10"]').click();
    await page.getByRole('menu').getByRole('menuitem', { name: 'Erklären lassen' }).click();
    const leiste = page.locator('[data-erklaeren]');
    // Die Belege stehen sofort da, die KI formuliert noch.
    await expect(leiste.locator('[data-erklaeren-wartet]')).toBeVisible();
    await expect(leiste.locator('[data-erklaeren-schritte] [data-zustand="laeuft"]')).toHaveText(/Die KI formuliert/);
    await expect(leiste).toContainText('Größte Buchungen');
    await expect(leiste.locator('[data-erklaeren-abbrechen]')).toBeVisible();
    await expect(leiste.locator('[data-erklaeren-text]')).toHaveAttribute('data-von-ki', 'ja');
    await expect(leiste.locator('[data-erklaeren-quelle]')).toContainText('Zahlen vom Programm, Text von der KI');
    await expect(leiste.locator('[data-erklaeren-schritte] [data-zustand="fertig"]')).toHaveCount(3);
    await expect(leiste.locator('[data-erklaeren-abbrechen]')).toHaveCount(0);
    // Jede Zahl des Textes steht in den Belegen (der Kern hat es geprüft; hier noch einmal von außen).
    const text = await leiste.locator('[data-erklaeren-text]').innerText();
    const belege = await leiste.locator('.ds-erkl__belege, .ds-erkl__wert').allInnerTexts();
    for (const zahl of text.match(/\d[\d.]*,\d\d/g) ?? []) expect(belege.join(' '), zahl).toContain(zahl);
  });

  test('mit KI: eine Antwort mit fremder Zahl wird verworfen – fester Satz und Achtung', async ({ page }) => {
    await durchsehen(page, '&ki=1&ki_ms=50');
    const freizeit = page.locator('[data-drill-zeile]').filter({ hasText: 'Freizeit' });
    await freizeit.click({ button: 'right' });
    await page.getByRole('menu').getByRole('menuitem', { name: 'Erklären lassen' }).click();
    const leiste = page.locator('[data-erklaeren]');
    await expect(leiste.locator('[data-erklaeren-text]')).toHaveAttribute('data-von-ki', 'nein');
    await expect(leiste.locator('[data-erklaeren-text]')).toContainText('Freizeit:');
    await expect(leiste.locator('[data-erklaeren-grund]')).toContainText('nicht in den Belegen stehen');
    await expect(leiste.locator('[data-erklaeren-schritte] [data-zustand="verworfen"]')).toHaveCount(1);
  });

  test('mit KI: „Abbrechen“ beendet das Warten, die Belege bleiben', async ({ page }) => {
    await durchsehen(page, '&ki=1&ki_ms=8000');
    await page.locator('[data-drill-erklaeren]').click();
    const leiste = page.locator('[data-erklaeren]');
    await leiste.locator('[data-erklaeren-abbrechen]').click();
    await expect(leiste).toContainText('Abgebrochen – es gilt der feste Satz des Programms.');
    await expect(leiste.locator('[data-erklaeren-text]')).toHaveAttribute('data-von-ki', 'nein');
    await expect(leiste.locator('[data-erklaeren-wartet]')).toHaveCount(0);
    await expect(leiste).toContainText('Belege');
  });
});

test('„Hineinsehen →“ am Wert eines Bereichs öffnet den Drill-down an dieser Stelle', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await oeffne(page, 'zustand=offen&seite=auswertungen');
  await page.locator('[data-ansicht="ausgaben_kategorie"]').click();
  await page.locator('[data-haupt-diagramm] > .aw-diagramm').waitFor();
  await page.locator('.aw-liste__wert').filter({ hasText: 'Lebensmittel' }).first().click();
  const dialog = page.locator('[data-wert-dialog]');
  const wert = await dialog.locator('.kennzahl [data-kennzahl]').innerText();
  await dialog.locator('[data-hineinsehen]').click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator('[data-ansicht="durchsehen"]')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByRole('navigation', { name: 'Weg' }).locator('[aria-current="location"]')).toHaveText('Lebensmittel');
  await expect(page.locator('[data-drill-summe]')).toHaveText(wert);
});

test('Gestaltungsregeln: keine Textlinks, kein roter Hauptknopf, Klickziele mindestens 44 px, Kleinschrift mindestens 12 px', async ({ page }) => {
  await durchsehen(page, '&szenario=vorjahr');
  const ansicht = page.locator('[data-durchsehen]');
  await expect(ansicht.locator('a')).toHaveCount(0);
  await expect(ansicht.locator('.knopf--haupt')).toHaveCount(0);
  for (const wahl of ['[data-drill-zeile]', '[data-drill-mehr]', '[data-monat]']) {
    const r = (await ansicht.locator(wahl).first().boundingBox())!;
    expect(r.height, wahl).toBeGreaterThanOrEqual(44);
  }
  const mehr = (await ansicht.locator('[data-drill-mehr]').first().boundingBox())!;
  expect(mehr.width).toBeGreaterThanOrEqual(44);
  const klein = await ansicht.evaluate((e) =>
    [...e.querySelectorAll<HTMLElement>('*')]
      .filter((x) => x.childNodes.length > 0 && [...x.childNodes].some((k) => k.nodeType === 3 && (k.textContent ?? '').trim() !== ''))
      .map((x) => parseFloat(getComputedStyle(x).fontSize))
      .filter((g) => g < 12),
  );
  expect(klein).toEqual([]);
  // Der „…“-Knopf sagt, ob sein Menü offen ist.
  const knopf = ansicht.locator('[data-drill-mehr]').first();
  await expect(knopf).toHaveAttribute('aria-expanded', 'false');
  await knopf.click();
  await expect(knopf).toHaveAttribute('aria-expanded', 'true');
  await page.keyboard.press('Escape');
  await expect(knopf).toHaveAttribute('aria-expanded', 'false');
});

test('900 px und 600 px: kein seitliches Überlaufen, Zeilen und Monate bleiben bedienbar', async ({ page }) => {
  for (const breite of [900, 600]) {
    await durchsehen(page, '&szenario=vorjahr', breite);
    const masse = await page.evaluate(() => [document.documentElement.scrollWidth, document.documentElement.clientWidth]);
    expect(masse[0], String(breite)).toBeLessThanOrEqual(masse[1] ?? 0);
    await expect(page.locator('[data-drill-zeile]').first()).toBeVisible();
    await expect(page.locator('[data-monat]').first()).toBeVisible();
  }
});

test.describe('Bildvergleich Durchsehen', () => {
  test('durchsehen-bereiche', async ({ page }) => {
    await durchsehen(page, '&szenario=vorjahr');
    await page.locator('[data-vergleich="vorjahr"]').click();
    await page.locator('[data-monat="2026-10"]').click();
    await page.locator('[data-monat="2026-11"]').click({ modifiers: ['Shift'] });
    await expect(page.locator('[data-vergleich-text]')).toContainText('Verglichen mit');
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('durchsehen-bereiche.png', { fullPage: true });
  });

  test('durchsehen-abschnitt-dunkel', async ({ page }) => {
    await durchsehen(page, '&szenario=vorjahr', 1440, 'dark');
    await page.locator('[data-monat="2026-03"]').click();
    await page.locator('[data-monat="2026-06"]').click({ modifiers: ['Shift'] });
    await expect(page.locator('[data-abschnitt]')).toHaveText('März bis Juni 2026');
    await page.locator('[data-monat="2026-05"]').hover();
    await expect(page).toHaveScreenshot('durchsehen-abschnitt-dunkel.png', { fullPage: true });
  });

  test('durchsehen-buchungen-900', async ({ page }) => {
    await durchsehen(page, '', 900);
    await page.locator(MOBILITAET).click();
    await page.locator('[data-drill-zeile]').first().click();
    await page.locator('[data-drill-zeile]').first().click();
    await expect(page.locator('[data-durchsehen]')).toHaveAttribute('data-ebene', 'buchungen');
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('durchsehen-buchungen-900.png', { fullPage: true });
  });

  test('durchsehen-menue', async ({ page }) => {
    await durchsehen(page);
    await page.locator('[data-drill-mehr="kategorie:10"]').click();
    await expect(page.getByRole('menu')).toBeVisible();
    await expect(page).toHaveScreenshot('durchsehen-menue.png');
  });

  test('durchsehen-erklaeren', async ({ page }) => {
    await durchsehen(page, '&ki=1&ki_ms=50');
    await page.locator('[data-drill-mehr="kategorie:10"]').click();
    await page.getByRole('menu').getByRole('menuitem', { name: 'Erklären lassen' }).click();
    await expect(page.locator('[data-erklaeren-text]')).toHaveAttribute('data-von-ki', 'ja');
    await expect(page).toHaveScreenshot('durchsehen-erklaeren.png');
  });

  test('durchsehen-erklaeren-dunkel-900', async ({ page }) => {
    await durchsehen(page, '', 900, 'dark');
    await page.locator('[data-drill-erklaeren]').click();
    await expect(page.locator('[data-erklaeren-text]')).toBeVisible();
    await expect(page).toHaveScreenshot('durchsehen-erklaeren-dunkel-900.png');
  });
});

test('Einstieg der Seite ist „Ausgaben durchsehen“ (erste Ansicht der Liste, gleich gewählt)', async ({ page }) => {
  await oeffne(page, 'zustand=offen&seite=auswertungen');
  await page.locator('[data-durchsehen][aria-busy="false"]').waitFor();
  await expect(page.locator('[data-ansicht]').first()).toHaveAttribute('data-ansicht', 'durchsehen');
  await expect(page.locator('[data-ansicht="durchsehen"]')).toHaveAttribute('aria-pressed', 'true');
  // Der gewohnte Ring ist die zweite Ansicht und einen Klick entfernt.
  await expect(page.locator('[data-ansicht]').nth(1)).toHaveAttribute('data-ansicht', 'ausgaben_kategorie');
  await page.locator('[data-ansicht="ausgaben_kategorie"]').click();
  await page.locator('[data-haupt-diagramm] > .aw-diagramm').waitFor();
});
