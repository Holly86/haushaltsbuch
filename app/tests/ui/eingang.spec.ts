import { expect, test, type Page } from '@playwright/test';
import { oeffne, oeffneSeite } from './hilfen';

// AP2 · Eingang: Bildvergleich und Bedienung. Die Vorschau spielt Ablegen und Antworten nur nach.

async function oeffneEingang(page: Page, zusatz = ''): Promise<void> {
  await oeffne(page, `zustand=offen&seite=eingang${zusatz}`);
  await page.locator('[data-dokument]').first().waitFor();
}

/** Zieht Dateien (nur Namen) über das Fenster; mit `ablegen` werden sie losgelassen. */
async function ziehen(page: Page, namen: string[], ablegen: boolean): Promise<void> {
  await page.evaluate(
    ({ namen, ablegen }) => {
      const fracht = new DataTransfer();
      namen.forEach((name) => fracht.items.add(new File(['erfunden'], name)));
      const ereignis = (art: string) =>
        new DragEvent(art, { dataTransfer: fracht, bubbles: true, cancelable: true });
      document.body.dispatchEvent(ereignis('dragenter'));
      document.body.dispatchEvent(ereignis('dragover'));
      if (ablegen) document.body.dispatchEvent(ereignis('drop'));
    },
    { namen, ablegen },
  );
}

test.describe('Bildvergleich Eingang', () => {
  test('eingang', async ({ page }) => {
    await oeffneEingang(page);
    await expect(page).toHaveScreenshot('eingang.png');
  });

  test('eingang-rueckfrage', async ({ page }) => {
    // Eine Datei abgelegt: neue Rückfrage oben in der Liste, Rückmeldung unten rechts.
    await oeffneEingang(page);
    await ziehen(page, ['Kassenbon Baumarkt.jpg'], true);
    await page.locator('[data-eingangsmeldung]').waitFor();
    await expect(page.locator('[data-dokument]')).toHaveCount(4);
    await expect(page).toHaveScreenshot('eingang-rueckfrage.png');
  });

  test('eingang-ziehen', async ({ page }) => {
    await oeffneSeite(page, 'start');
    await ziehen(page, ['Kontoauszug.pdf'], false);
    await page.locator('[data-ablage-hinweis]').waitFor();
    await expect(page).toHaveScreenshot('eingang-ziehen.png');
  });

  test('eingang-dunkel-900px', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.setViewportSize({ width: 900, height: 900 });
    await oeffneEingang(page);
    await expect(page).toHaveScreenshot('eingang-dunkel-900px.png');
  });
});

test('Eingang zeigt die Dokumente des Beispielhaushalts, neueste oben, mit Status und Ergebnis', async ({ page }) => {
  await oeffneEingang(page);
  const zeilen = page.locator('[data-dokument]');
  await expect(zeilen).toHaveCount(3);
  await expect(zeilen.locator('.dokument__titel')).toHaveText([
    'Rechnung Druckerei Nordlicht.pdf',
    'Garantieschein Wasserkocher.pdf',
    'Kontoauszug Kreditkarte 11/2026',
  ]);
  await expect(zeilen.locator('.pille')).toHaveText(['Rückfrage', 'abgelegt', 'gebucht']);
  await expect(zeilen.nth(0).locator('.dokument__unter')).toContainText('Art noch offen · 29.11.2026 · PDF');
  await expect(zeilen.nth(2).locator('.dokument__ergebnis')).toContainText('Saldenprobe stimmt.');
  await expect(zeilen.nth(2).locator('.dokument__ergebnis')).toContainText('Kreditkarte, 20.10.–20.11.2026');
  await expect(page.getByText('3 Dokumente, 1 wartet auf eine Antwort')).toBeVisible();
  // Jede Zeile hat ihr Original.
  await expect(page.getByRole('button', { name: 'Original öffnen' })).toHaveCount(3);
  await page.getByRole('button', { name: 'Original öffnen' }).first().click();
  await expect(page.getByRole('alert')).toHaveCount(0);
});

test('Rückfrage direkt an der Zeile beantworten: ein Klick, dann ist sie erledigt', async ({ page }) => {
  await oeffneEingang(page);
  const zeile = page.locator('[data-dokument]').first();
  const frage = zeile.getByRole('group', { name: 'Rückfrage zu Rechnung Druckerei Nordlicht.pdf' });
  await expect(frage).toContainText('Was für ein Dokument ist das?');
  // Die ersten drei Arten stehen als Knopf da, die übrigen unter „Weitere …“.
  await expect(frage.getByRole('button')).toHaveText(['Kontoauszug', 'Kassenbon', 'Rechnung', 'Weitere … ▾']);
  await frage.getByRole('button', { name: /^Weitere/ }).click();
  await expect(frage.getByRole('menuitem')).toHaveText([
    'Garantieschein',
    'Vertrag oder Versicherung',
    'Steuerbeleg oder Bescheinigung',
    'Nebenkostenabrechnung',
    'Foto eines Zählerstands',
    'Sonstiges',
  ]);
  // Ein Klick daneben schließt das Menü wieder.
  await page.locator('.dokument__titel').first().click();
  await expect(frage.getByRole('menu')).toHaveCount(0);
  await frage.getByRole('button', { name: 'Rechnung', exact: true }).click();
  await expect(zeile.locator('.pille')).toHaveText('abgelegt');
  await expect(zeile.locator('.dokument__ergebnis')).toContainText('Als Rechnung abgelegt.');
  await expect(zeile.locator('.dokument__unter')).toContainText('Rechnung · 29.11.2026');
  await expect(page.getByRole('group', { name: /Rückfrage/ })).toHaveCount(0);
  await expect(page.getByText('3 Dokumente', { exact: true })).toBeVisible();
});

test('Tastatur: Tab erreicht „Weitere …“, Pfeile wählen im Menü, Enter antwortet', async ({ page }) => {
  await oeffneEingang(page);
  let aufWeitere = false;
  for (let i = 0; i < 40 && !aufWeitere; i++) {
    await page.keyboard.press('Tab');
    aufWeitere = await page.evaluate(
      () =>
        document.activeElement?.closest('.rueckfrage') !== null &&
        (document.activeElement?.textContent ?? '').startsWith('Weitere'),
    );
  }
  expect(aufWeitere, 'Tab erreicht „Weitere …“').toBe(true);
  await page.keyboard.press('Enter');
  await expect(page.getByRole('menuitem', { name: 'Garantieschein' })).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(page.getByRole('menuitem', { name: 'Vertrag oder Versicherung' })).toBeFocused();
  await page.keyboard.press('ArrowUp');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-dokument]').first().locator('.dokument__ergebnis')).toContainText(
    'Als Garantieschein abgelegt.',
  );
});

test('Quellen: zu nur Pillen und „Umsätze abrufen“, aufgeklappt Bank, Paperless und Ordner', async ({ page }) => {
  await oeffneEingang(page, '&ordner=ein&psd2=verbunden');
  const quellen = page.locator('[data-quellen]');
  const knopf = quellen.getByRole('button', { name: /^Quellen/ });
  await expect(knopf).toHaveAttribute('aria-expanded', 'false');
  await expect(quellen.locator('[data-quelle]')).toHaveText(['Bankbereit', 'Paperlessaus', 'Ordnerbeobachtet']);
  await expect(quellen.getByRole('button', { name: 'Umsätze abrufen' })).toBeVisible();
  await expect(page.locator('[data-abruf-konto]')).toHaveCount(0);
  // Aufklappen (Tastatur): Konten des Abrufs, Paperless aus mit Weg zu den Einstellungen, Ordner mit Stand.
  await knopf.focus();
  await page.keyboard.press('Enter');
  await expect(knopf).toHaveAttribute('aria-expanded', 'true');
  await expect(page.locator('[data-abruf-konto="1"]')).toContainText('Zuletzt abgerufen am 28.11.2026');
  await expect(page.locator('[data-abruf-weg="psd2"]')).toContainText('Tagesgeld');
  await expect(page.locator('[data-paperless-aus]')).toContainText('Das Abholen ist ausgeschaltet.');
  await expect(page.locator('[data-paperless-zeile]')).toHaveCount(0);
  await expect(page.locator('[data-ordner-zeile]')).toContainText('5 Dateien übernommen.');
  // Der Zustand wird gemerkt.
  await page.reload();
  await page.locator('[data-dokument]').first().waitFor();
  await expect(page.locator('[data-quellen]').getByRole('button', { name: /^Quellen/ })).toHaveAttribute('aria-expanded', 'true');
  // Die Liste bleibt erreichbar: Einrichten führt zu den Paperless-Einstellungen.
  await page.locator('[data-paperless-aus]').getByRole('button', { name: 'Einrichten →' }).click();
  await expect(page).toHaveURL(/seite=ki/);
});

test('Quellen: weicht ein Kontostand der Bank ab, ist das eine Warnung – Pille rot, Einzelheiten offen', async ({ page }) => {
  // Nur für die Anzeige: der Vergleich des ersten Kontos wird auf „weicht ab“ gesetzt (erfundener Satz).
  await page.route('**/vorschau-daten.json', async (route) => {
    const antwort = await route.fetch();
    const daten = await antwort.json();
    const vergleich = daten.bankabruf.ansicht.konten[0].vergleich;
    vergleich.stimmt = false;
    vergleich.urteil = 'Unterschied −12,50 €';
    await route.fulfill({ response: antwort, json: daten });
  });
  await oeffneEingang(page);
  const quellen = page.locator('[data-quellen]');
  await expect(quellen.locator('[data-quelle="Bank"] .pille--achtung')).toHaveText('weicht ab');
  await expect(quellen.getByRole('button', { name: /^Quellen/ })).toHaveAttribute('aria-expanded', 'true');
  await expect(page.locator('[data-abruf-konto="1"] .pille--achtung')).toHaveText('Unterschied −12,50 €');
});

test('Ziehen auf jeder Seite: Hinweisfläche, Rückmeldung, Dokument steht im Eingang', async ({ page }) => {
  await oeffneSeite(page, 'konten');
  const hinweis = page.locator('[data-ablage-hinweis]');
  await expect(hinweis).toHaveCount(0);
  await ziehen(page, ['Kontoauszug Dezember.pdf', 'Beleg.jpg'], false);
  await expect(hinweis).toHaveText('Hier loslassen – kommt in den Eingang');
  // Loslassen: Hinweisfläche weg, Rückmeldung je Datei.
  await ziehen(page, ['Kontoauszug Dezember.pdf', 'Beleg.jpg'], true);
  await expect(hinweis).toHaveCount(0);
  const meldung = page.locator('[data-eingangsmeldung]');
  await expect(meldung.locator('li')).toHaveCount(2);
  await expect(meldung).toContainText('Kontoauszug Dezember.pdf:');
  await expect(meldung).toContainText('Beleg.jpg: Was für ein Dokument ist das?');

  await page.getByRole('navigation').getByRole('button', { name: 'Eingang' }).click();
  const zeilen = page.locator('[data-dokument]');
  await expect(zeilen).toHaveCount(5);
  await expect(zeilen.locator('.dokument__titel').first()).toHaveText('Beleg.jpg');
  await expect(page.getByText('5 Dokumente, 2 warten auf eine Antwort')).toBeVisible();

  // Dieselbe Datei noch einmal: Hinweis „schon da“, nichts doppelt.
  await ziehen(page, ['Beleg.jpg'], true);
  await expect(meldung).toContainText('Diese Datei ist schon im Eingang.');
  await expect(zeilen).toHaveCount(5);

  await meldung.getByRole('button', { name: 'Schließen' }).click();
  await expect(meldung).toHaveCount(0);
});

test('Ziehen ohne Dateien (z. B. markierter Text) zeigt keine Hinweisfläche', async ({ page }) => {
  await oeffneSeite(page, 'start');
  await page.evaluate(() => {
    const fracht = new DataTransfer();
    fracht.setData('text/plain', 'nur Text');
    document.body.dispatchEvent(new DragEvent('dragenter', { dataTransfer: fracht, bubbles: true }));
  });
  await expect(page.locator('[data-ablage-hinweis]')).toHaveCount(0);
});

test('„Dateien wählen“ nimmt eine Datei auf und meldet das Ergebnis', async ({ page }) => {
  await oeffneEingang(page);
  await page.getByRole('button', { name: 'Dateien wählen' }).click();
  await expect(page.locator('[data-eingangsmeldung]')).toContainText('Vorschau:');
  await expect(page.locator('[data-dokument]')).toHaveCount(4);
  await expect(page.locator('[data-dokument]').first().locator('.pille')).toHaveText('gebucht');
});

test('Nur zum Ansehen geöffnet: Ablegen und Antworten sind aus, Original bleibt abrufbar', async ({ page }) => {
  await oeffneEingang(page, '&nurlesen=1');
  await expect(page.getByRole('button', { name: 'Dateien wählen' })).toBeDisabled();
  const frage = page.getByRole('group', { name: /Rückfrage/ });
  for (const knopf of await frage.getByRole('button').all()) {
    await expect(knopf).toBeDisabled();
  }
  await expect(page.getByRole('button', { name: 'Original öffnen' }).first()).toBeEnabled();
  await ziehen(page, ['Beleg.jpg'], true);
  await expect(page.locator('[data-eingangsmeldung]')).toContainText('nur zum Ansehen geöffnet');
  await expect(page.locator('[data-dokument]')).toHaveCount(3);
});

test('Eingang hält die Gestaltungsregeln: ein Hauptknopf, keine Textlinks, kein Überlaufen bei 900 px', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 800 });
  await oeffneEingang(page);
  await ziehen(page, ['Ein sehr langer Dateiname ohne Leerzeichen_'.padEnd(140, 'x') + '.pdf'], true);
  await page.locator('[data-eingangsmeldung]').waitFor();
  await expect(page.locator('.knopf--haupt:visible')).toHaveCount(1);
  await expect(page.locator('a')).toHaveCount(0);
  const unterstrichen = await page.evaluate(
    () =>
      [...document.querySelectorAll<HTMLElement>('body *')].filter((element) =>
        getComputedStyle(element).textDecorationLine.includes('underline'),
      ).length,
  );
  expect(unterstrichen).toBe(0);
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt).toBeLessThanOrEqual(masse.fenster);
  // Keine Geldbeträge als Kennzahl: Der Eingang zeigt nur fertige Sätze aus dem Kern.
  await expect(page.locator('[data-kennzahl]')).toHaveCount(0);
});
