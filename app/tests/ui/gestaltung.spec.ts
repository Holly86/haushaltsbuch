// Schritt 10 · B: Die Gestaltungs-Grundlage als Tests – mitgelieferte Schriften, Kontraste und
// Schriftgrößen auf allen Seiten, Knopf-Stufen, Klickziele, Seitenleiste in der neuen Form und
// Bewegung (vorhanden, abschaltbar, kein Hochzählen von Zahlen).
import { expect, test, type Page } from '@playwright/test';
import { HILFE, MENUE, teilKennung } from '../../src/bereiche';
import { oeffne, oeffneSeite } from './hilfen';

const UNTERSEITEN = [...MENUE.flatMap((g) => g.unterseiten), HILFE].map((u) => ({
  titel: u.titel,
  adresse: u.teil ? `${u.seite}&reiter=${teilKennung(u.teil)}` : u.seite,
}));

async function seiteOeffnen(page: Page, adresse: string) {
  await oeffne(page, `zustand=offen&seite=${adresse}`);
  await page.locator('.datenstand').waitFor();
  await page.waitForLoadState('networkidle');
  await page.waitForTimeout(150);
}

test('die drei Schriften liegen bei und werden nicht aus dem Netz geladen', async ({ page }) => {
  const fremd: string[] = [];
  page.on('request', (anfrage) => {
    const adresse = new URL(anfrage.url());
    if (adresse.hostname !== 'localhost' && adresse.protocol !== 'data:') fremd.push(anfrage.url());
  });
  await oeffneSeite(page, 'start');
  const geladen = await page.evaluate(() =>
    ['700 30px "Bricolage Grotesque"', '500 15px "Instrument Sans"', '500 12px "JetBrains Mono"'].map((s) => document.fonts.check(s)),
  );
  expect(geladen).toEqual([true, true, true]);
  const schrift = (auswahl: string) => page.locator(auswahl).first().evaluate((e) => getComputedStyle(e).fontFamily);
  expect(await schrift('h1')).toContain('Bricolage Grotesque');
  expect(await schrift('body')).toContain('Instrument Sans');
  expect(await schrift('.kennzahl__wert')).toContain('Bricolage Grotesque');
  expect(await schrift('.kennzahl__titel')).toContain('JetBrains Mono');
  expect(await schrift('.kontozeile__stand')).toContain('JetBrains Mono');
  expect(fremd, 'keine Anfrage an fremde Rechner').toEqual([]);
});

/** Texte unter 4,5:1 oder unter 12 px im sichtbaren Dokument (ohne Bank-Kürzel im Zeichen und Gesperrtes). */
async function schwacheTexte(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    type Farbe = [number, number, number, number];
    const zahl = (t: string): Farbe | null => {
      const m = t.match(/rgba?\(([\d.]+),\s*([\d.]+),\s*([\d.]+)(?:,\s*([\d.]+))?\)/);
      return m ? [Number(m[1]), Number(m[2]), Number(m[3]), m[4] === undefined ? 1 : Number(m[4])] : null;
    };
    const hell = ([r, g, b]: Farbe) => {
      const f = (v: number) => {
        const x = v / 255;
        return x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4;
      };
      return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
    };
    const ueber = (oben: Farbe, unten: Farbe): Farbe => [
      oben[0] * oben[3] + unten[0] * (1 - oben[3]),
      oben[1] * oben[3] + unten[1] * (1 - oben[3]),
      oben[2] * oben[3] + unten[2] * (1 - oben[3]),
      1,
    ];
    const hintergrund = (e: Element): Farbe => {
      const kette: Farbe[] = [];
      for (let x: Element | null = e; x; x = x.parentElement) {
        const f = zahl(getComputedStyle(x).backgroundColor);
        if (f && f[3] > 0) {
          kette.push(f);
          if (f[3] === 1) break;
        }
      }
      let f: Farbe = [255, 255, 255, 1];
      for (const o of kette.reverse()) f = ueber(o, f);
      return f;
    };
    const fehler: string[] = [];
    const lauf = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    const gesehen = new Set<Element>();
    while (lauf.nextNode()) {
      const text = lauf.currentNode.textContent?.trim() ?? '';
      const e = lauf.currentNode.parentElement;
      if (!text || !e || gesehen.has(e)) continue;
      gesehen.add(e);
      if (e.getClientRects().length === 0) continue;
      const stil = getComputedStyle(e);
      if (stil.visibility === 'hidden') continue;
      if (e.closest('.nur-vorlesen, .bankzeichen, [disabled], [aria-disabled="true"], [aria-hidden="true"]')) continue;
      const vorn = zahl(stil.color);
      if (!vorn) continue;
      const hinten = hintergrund(e);
      const l1 = hell(ueber(vorn, hinten));
      const l2 = hell(hinten);
      const kontrast = (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
      const groesse = parseFloat(stil.fontSize);
      const wer = `${e.tagName.toLowerCase()}.${String(e.className).split(/\s+/).join('.')} „${text.slice(0, 30)}“`;
      if (kontrast < 4.5) fehler.push(`Kontrast ${kontrast.toFixed(2)}: ${wer}`);
      if (groesse < 12) fehler.push(`Schrift ${groesse} px: ${wer}`);
    }
    return fehler;
  });
}

// Je Unterseite ein Test (eine frische Seite je Test – viele Seitenwechsel in einer Sitzung überfordern die Vorschau).
for (const thema of ['light', 'dark'] as const) {
  const name = thema === 'light' ? 'hell' : 'dunkel';
  test.describe(`Kontrast mindestens 4,5:1 und Schrift mindestens 12 px (${name})`, () => {
    test.beforeEach(async ({ page }) => {
      await page.emulateMedia({ colorScheme: thema });
    });
    for (const u of UNTERSEITEN) {
      test(`Lesbarkeit ${name}: ${u.titel} (${u.adresse})`, async ({ page }) => {
        await seiteOeffnen(page, u.adresse);
        expect(await schwacheTexte(page), u.titel).toEqual([]);
      });
    }
    test(`Lesbarkeit ${name}: Dialoge und Menü`, async ({ page }) => {
      await oeffneSeite(page, 'konten');
      await page.locator('[data-konto-zeile]').first().click();
      await page.locator('[data-seitenpanel]').waitFor();
      expect(await schwacheTexte(page), 'Konto-Dialog').toEqual([]);
      await page.keyboard.press('Escape');
      await page.getByRole('button', { name: '+ Neu', exact: true }).click();
      await page.locator('dialog[open]').waitFor();
      expect(await schwacheTexte(page), 'Dialog „Neu anlegen“').toEqual([]);
      await page.keyboard.press('Escape');
      await page.getByRole('button', { name: 'Haushaltsmenü' }).click();
      expect(await schwacheTexte(page), 'Haushaltsmenü').toEqual([]);
    });
  });
}

test('Knöpfe: Hauptknopf rot, zweite Stufe Tinte, dritte umrandet; harter Schatten nur beim Überfahren und nur an Knöpfen', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await oeffneSeite(page, 'konten');
  const stil = (auswahl: string) =>
    page
      .locator(auswahl)
      .first()
      .evaluate((e) => {
        const s = getComputedStyle(e);
        return { flaeche: s.backgroundColor, schrift: s.color, rand: s.borderTopColor, schatten: s.boxShadow, radius: s.borderTopLeftRadius };
      });
  const tinte = await page.evaluate(() => getComputedStyle(document.body).color);
  const haupt = await stil('main .knopf--haupt');
  expect(haupt.flaeche).toBe('rgb(196, 18, 47)');
  expect(haupt.schrift).toBe('rgb(255, 255, 255)');
  expect(haupt.schatten).toBe('none');
  const zweite = await stil('.kopfleiste .knopf--dunkel');
  expect(zweite.flaeche).toBe(tinte);
  expect(parseFloat(zweite.radius)).toBeLessThanOrEqual(3);

  await oeffneSeite(page, 'start');
  const dritte = await stil('[data-start-anpassen-knopf]');
  expect(dritte.flaeche).toBe('rgba(0, 0, 0, 0)');
  expect(dritte.rand).toBe(tinte);
  // Beim Überfahren: harter Schatten ohne Weichzeichner (… 4px 4px 0px 0px).
  await page.locator('[data-start-anpassen-knopf]').hover();
  await page.waitForTimeout(100);
  const drueber = await stil('[data-start-anpassen-knopf]');
  expect(drueber.schatten).toMatch(/4px 4px 0px 0px$/);
  // Abschnitte der Seite tragen keinen Schatten und keine runden Ecken.
  const karte = await stil('main .karte');
  expect(karte.schatten).toBe('none');
  expect(karte.radius).toBe('0px');
  // Sprung-Knöpfe „→“ sind rote Text-Aktionen.
  const weiter = await stil('main .knopf--weiter');
  expect(weiter.schrift).toBe('rgb(196, 18, 47)');
  expect(weiter.flaeche).toBe('rgba(0, 0, 0, 0)');
});

test('Klickziele der Knöpfe sind mindestens 44 px hoch (kleine Knöpfe über ihre Klickfläche)', async ({ page }) => {
  for (const seite of ['start', 'konten', 'eingang']) {
    await oeffneSeite(page, seite);
    const zuKlein = await page.evaluate(() =>
      [...document.querySelectorAll<HTMLElement>('.knopf')]
        .filter((e) => e.getClientRects().length > 0)
        .map((e) => {
          const danach = getComputedStyle(e, '::after');
          const mehr = danach.content === 'none' ? 0 : -2 * Math.min(0, parseFloat(danach.top) || 0);
          return { hoehe: e.getBoundingClientRect().height + mehr, wer: (e.textContent ?? '').trim().slice(0, 30) };
        })
        .filter((k) => k.hoehe < 43.5)
        .map((k) => `${k.wer}: ${k.hoehe}`),
    );
    expect(zuKlein, seite).toEqual([]);
  }
});

test('Seitenleiste in der neuen Form: hell wie die Seite, offene Seite mit rotem Quadrat, Gruppenkopf in der Titelschrift', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await oeffneSeite(page, 'konten');
  const leiste = page.getByRole('navigation', { name: 'Bereiche' });
  const seitenFlaeche = await page.evaluate(() => getComputedStyle(document.body).backgroundColor);
  expect(await leiste.evaluate((e) => getComputedStyle(e).backgroundColor)).toBe(seitenFlaeche);
  const aktiv = leiste.locator('[aria-current="page"]');
  await expect(aktiv).toHaveText('Konten');
  expect(await aktiv.evaluate((e) => getComputedStyle(e, '::before').backgroundColor)).toBe('rgb(196, 18, 47)');
  expect(await aktiv.evaluate((e) => getComputedStyle(e).backgroundColor)).toBe('rgba(0, 0, 0, 0)');
  const gruppe = leiste.locator('[data-gruppe="geld"]');
  expect(await gruppe.evaluate((e) => getComputedStyle(e).fontFamily)).toContain('Bricolage Grotesque');
  // Eine andere Unterseite trägt kein Quadrat.
  const andere = leiste.getByRole('button', { name: 'Buchungen', exact: true });
  expect(await andere.evaluate((e) => getComputedStyle(e, '::before').backgroundColor)).toBe('rgba(0, 0, 0, 0)');
});

test.describe('Bewegung', () => {
  test('mit Bewegung: Dialog blendet mit Skalierung ein, Zahlen blenden ein und zählen nicht hoch', async ({ browser }) => {
    test.setTimeout(60_000);
    const kontext = await browser.newContext({ reducedMotion: 'no-preference', locale: 'de-DE', timezoneId: 'Europe/Berlin' });
    const page = await kontext.newPage();
    await page.goto('/?zustand=offen&seite=start');
    const zahl = page.locator('.kennzahl--gross [data-kennzahl]');
    await zahl.waitFor();
    // Die Zahl steht vom ersten Augenblick an fertig da – sie wird nur eingeblendet.
    const sofort = await zahl.textContent();
    expect(await page.locator('.kennzahl--gross .kennzahl__wert').evaluate((e) => getComputedStyle(e).animationName)).toBe('einblenden');
    await page.waitForTimeout(600);
    expect(await zahl.textContent()).toBe(sofort);
    expect(await page.locator('.start__haupt > *').first().evaluate((e) => getComputedStyle(e).animationName)).toBe('erscheinen');
    await page.getByRole('button', { name: '+ Neu', exact: true }).click();
    const dialog = page.locator('dialog[open]');
    await dialog.waitFor();
    const bewegung = await dialog.evaluate((e) => {
      const s = getComputedStyle(e);
      return { name: s.animationName, dauer: parseFloat(s.animationDuration) };
    });
    expect(bewegung.name).toBe('dialog-auf');
    expect(bewegung.dauer).toBeGreaterThanOrEqual(0.15);
    expect(bewegung.dauer).toBeLessThanOrEqual(0.4);
    await kontext.close();
  });

  test('„weniger Bewegung“ schaltet alles ab', async ({ page }) => {
    await oeffneSeite(page, 'start');
    await page.getByRole('button', { name: '+ Neu', exact: true }).click();
    const dialog = page.locator('dialog[open]');
    await dialog.waitFor();
    expect(await dialog.evaluate((e) => getComputedStyle(e).animationName)).toBe('none');
    const dauern = await page.evaluate(() =>
      [...document.querySelectorAll('.knopf, .kennzahl__wert, .start__haupt > *')].map((e) => {
        const s = getComputedStyle(e);
        return Math.max(parseFloat(s.transitionDuration) || 0, s.animationName === 'none' ? 0 : parseFloat(s.animationDuration) || 0);
      }),
    );
    expect(Math.max(...dauern)).toBeLessThan(0.001);
  });
});
