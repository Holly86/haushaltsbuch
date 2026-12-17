import { expect, test, type Page } from '@playwright/test';
import { HILFE, MENUE, teilKennung } from '../../src/bereiche';
import { ALLE_SEITEN, kennzahlen, oeffne, oeffneSeite } from './hilfen';

test('gleiche Zahl = gleicher Wert (Start, Konten, Seitenpanel)', async ({ page }) => {
  const alle: Record<string, Set<string>> = {};
  const merken = (gefunden: Record<string, string[]>) => {
    for (const [name, texte] of Object.entries(gefunden)) {
      const menge = (alle[name] ??= new Set());
      texte.forEach((text) => menge.add(text));
    }
  };

  // Start, dazu das Seitenpanel jeder Kennzahl
  await oeffneSeite(page, 'start');
  const start = await kennzahlen(page);
  merken(start);
  const rechenwegKnoepfe = page.getByRole('button', { name: 'Wie gerechnet?' });
  for (let i = 0; i < (await rechenwegKnoepfe.count()); i++) {
    await rechenwegKnoepfe.nth(i).click();
    await page.locator('[data-seitenpanel]').waitFor();
    merken(await kennzahlen(page));
    await page.keyboard.press('Escape');
    await expect(page.locator('[data-seitenpanel]')).toHaveCount(0);
  }

  // Konten, dazu das Seitenpanel jedes Kontos
  await oeffneSeite(page, 'konten');
  const konten = await kennzahlen(page);
  merken(konten);
  const zeilen = page.locator('[data-konto-zeile]');
  const anzahl = await zeilen.count();
  expect(anzahl).toBeGreaterThan(0);
  for (let i = 0; i < anzahl; i++) {
    await zeilen.nth(i).click();
    await page.locator('[data-seitenpanel]').waitFor();
    merken(await kennzahlen(page));
    await page.keyboard.press('Escape');
    await expect(page.locator('[data-seitenpanel]')).toHaveCount(0);
  }

  expect(Object.keys(alle).length).toBeGreaterThan(anzahl);
  for (const [name, texte] of Object.entries(alle)) {
    expect([...texte], `Kennzahl „${name}“ hat überall denselben Text`).toHaveLength(1);
    expect([...texte][0]).not.toBe('');
  }

  // Die Summe auf Start ist die Summenzeile in Konten.
  expect(start['auf_allen_konten']?.[0]).toBeTruthy();
  expect(konten['auf_allen_konten']?.[0]).toBe(start['auf_allen_konten']?.[0]);
  await expect(page.locator('.tabelle__summe [data-kennzahl]')).toHaveText(start['auf_allen_konten']?.[0] ?? '');
});

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

test('bei 900 px Breite läuft keine Seite seitlich über', async ({ page }) => {
  // Der Test öffnet über ein Dutzend Seiten nacheinander – mehr Zeit als die üblichen 30 s.
  test.setTimeout(120_000);
  await page.setViewportSize({ width: 900, height: 800 });
  for (const seite of ALLE_SEITEN) {
    await oeffneSeite(page, seite);
    await ohneUeberlauf(page, seite);
  }
  // Konten mit offenem Seitenpanel
  await oeffneSeite(page, 'konten');
  await page.locator('[data-konto-zeile]').first().click();
  await page.locator('[data-seitenpanel]').waitFor();
  await ohneUeberlauf(page, 'konten mit Panel');
  // Start mit offenem Rechenweg
  await oeffneSeite(page, 'start');
  await page.getByRole('button', { name: 'Wie gerechnet?' }).first().click();
  await ohneUeberlauf(page, 'start mit Panel');
  // Bildschirme vor dem Öffnen
  for (const zustand of ['gesperrt', 'fremd', 'neu']) {
    await oeffne(page, `zustand=${zustand}`);
    await ohneUeberlauf(page, zustand);
  }
});

test('im schmalen Fenster öffnet ☰ die Seitenleiste über der Seite; eine Wahl schließt sie wieder', async ({
  page,
}) => {
  await page.setViewportSize({ width: 900, height: 800 });
  await oeffneSeite(page, 'start');
  const leiste = page.getByRole('navigation', { name: 'Bereiche' });
  await expect(leiste).toHaveCount(0);
  await page.getByRole('button', { name: 'Menü ausklappen' }).click();
  await expect(leiste).toBeVisible();
  await leiste.locator('[data-gruppe="geld"]').click();
  await leiste.getByRole('button', { name: 'Buchungen', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Buchungen' })).toBeVisible();
  await expect(leiste).toHaveCount(0);
});

test('keine unterstrichenen Texte, höchstens ein roter Hauptknopf je Seite', async ({ page }) => {
  // Der Test öffnet über ein Dutzend Seiten nacheinander – mehr Zeit als die üblichen 30 s.
  test.setTimeout(120_000);
  const pruefen = async (was: string) => {
    const unterstrichen = await page.evaluate(() =>
      [...document.querySelectorAll<HTMLElement>('body *')]
        .filter((element) => element.getClientRects().length > 0)
        .filter((element) => getComputedStyle(element).textDecorationLine.includes('underline'))
        .map((element) => element.outerHTML.slice(0, 80)),
    );
    expect(unterstrichen, `${was}: nichts Unterstrichenes`).toEqual([]);
    expect(await page.locator('a').count(), `${was}: keine Textlinks`).toBe(0);
    const hauptknoepfe = await page.locator('.knopf--haupt:visible').count();
    expect(hauptknoepfe, `${was}: höchstens ein Hauptknopf`).toBeLessThanOrEqual(1);
  };

  for (const seite of ALLE_SEITEN) {
    await oeffneSeite(page, seite);
    await pruefen(seite);
  }
  await oeffneSeite(page, 'konten');
  await page.locator('[data-konto-zeile]').first().click();
  await pruefen('konten mit Panel');
  for (const zustand of ['gesperrt', 'fremd', 'neu']) {
    await oeffne(page, `zustand=${zustand}`);
    await pruefen(zustand);
  }
});

test('Platzhalterseiten sind ehrlich und zeigen keine Zahlen', async ({ page }) => {
  // Schritt 3 (S1): Steuern hat Inhalt. Geprüft wird jede Seite, die noch Platzhalter ist.
  for (const seite of ALLE_SEITEN) {
    await oeffneSeite(page, seite);
    if ((await page.getByText('Dieser Bereich kommt in einem späteren Schritt.').count()) === 0) continue;
    await expect(page.locator('[data-kennzahl]')).toHaveCount(0);
  }
});

// ═══════════════════════ Gestaltungsregeln (AGENTS.md › Gestaltung) ═══════════════════════
// Je Unterseite der Seitenleiste ein Test, damit man sieht, welche Seite eine Regel verletzt:
// höchstens ein roter Hauptknopf, Rot gefüllt nur am Hauptknopf, Eingabefelder getönt, keine Reiter-Zeile
// als oberste Ebene. Dazu je Dialog: höchstens ein roter Hauptknopf, Felder getönt, kein zweiter roter Knopf.

const UNTERSEITEN = [...MENUE.flatMap((g) => g.unterseiten), HILFE].map((u) => ({
  titel: u.titel,
  adresse: u.teil ? `${u.seite}&reiter=${teilKennung(u.teil)}` : u.seite,
}));

/** Verstöße gegen die Gestaltungsregeln im sichtbaren Teil unter `wurzel` (Seite oder Dialog). */
async function verstoesse(page: Page, wurzel: 'seite' | 'dialog'): Promise<string[]> {
  return page.evaluate((wo) => {
    const fehler: string[] = [];
    const sichtbar = (e: Element) => (e as HTMLElement).getClientRects().length > 0;
    const offenerDialog = document.querySelector('dialog[open]');
    const bereiche: Element[] =
      wo === 'dialog' ? (offenerDialog ? [offenerDialog] : []) : [...document.querySelectorAll('main')];
    const imDialog = (e: Element) => wo === 'seite' && e.closest('dialog') !== null;
    const kurz = (e: Element) =>
      `${e.tagName.toLowerCase()}${e.className ? '.' + String(e.className).trim().split(/\s+/).join('.') : ''} „${(e.textContent ?? '').trim().slice(0, 40)}“`;
    const farbe = (text: string) => {
      const m = text.match(/rgba?\(([\d.]+),\s*([\d.]+),\s*([\d.]+)(?:,\s*([\d.]+))?\)/);
      return m ? { r: Number(m[1]), g: Number(m[2]), b: Number(m[3]), a: m[4] === undefined ? 1 : Number(m[4]) } : null;
    };

    for (const bereich of bereiche) {
      // 1. Höchstens ein roter Hauptknopf.
      const haupt = [...bereich.querySelectorAll('.knopf--haupt')].filter((e) => sichtbar(e) && !imDialog(e));
      if (haupt.length > 1) fehler.push(`${haupt.length} rote Hauptknöpfe: ${haupt.map(kurz).join(', ')}`);

      // 2. Rot gefüllt ist nur der Hauptknopf (zweite Stufe: Tinte, dritte: umrandet). Schritt 10 · B.
      for (const knopf of bereich.querySelectorAll('button, .knopf')) {
        if (!sichtbar(knopf) || imDialog(knopf) || knopf.classList.contains('knopf--haupt')) continue;
        const f = farbe(getComputedStyle(knopf).backgroundColor);
        if (f && f.a > 0.5 && f.r > 170 && f.g < 60 && f.b < 90) fehler.push(`rot gefüllter Knopf, der kein Hauptknopf ist: ${kurz(knopf)}`);
      }

      // 3. Eingabefelder getönt (nicht reinweiß).
      const felder = bereich.querySelectorAll(
        'input:not([type="checkbox"]):not([type="radio"]):not([type="hidden"]):not([type="range"]):not([type="color"]):not([type="file"]), select, textarea',
      );
      for (const feld of felder) {
        if (!sichtbar(feld) || imDialog(feld)) continue;
        const f = farbe(getComputedStyle(feld).backgroundColor);
        if (f && f.a > 0.5 && f.r === 255 && f.g === 255 && f.b === 255)
          fehler.push(`weißes Eingabefeld: ${kurz(feld)}`);
      }

      // 4. Keine Reiter-Zeile als oberste Ebene (nur kleine Umschalter innerhalb einer Seite).
      if (wo === 'seite') {
        const breite = bereich.getBoundingClientRect().width;
        for (const reiter of bereich.querySelectorAll('[role="tablist"], .reiter')) {
          if (!sichtbar(reiter) || imDialog(reiter)) continue;
          const r = reiter.getBoundingClientRect();
          const oben = [...bereich.querySelectorAll('.karte, section')]
            .filter(sichtbar)
            .every((k) => k.contains(reiter) || k.getBoundingClientRect().top >= r.bottom - 1);
          if (r.width > breite * 0.6 || oben) fehler.push(`Reiter-Zeile als oberste Ebene: ${kurz(reiter)}`);
        }
      }
    }
    return fehler;
  }, wurzel);
}

async function seiteOeffnen(page: Page, adresse: string) {
  await oeffne(page, `zustand=offen&seite=${adresse}`);
  await page.locator('.datenstand').waitFor();
  // Ansichten laden nach dem ersten Zeichnen; kurz warten, bis die Seite steht.
  await page.waitForLoadState('networkidle');
  await page.waitForTimeout(150);
}

test.describe('Gestaltung je Seite (hell)', () => {
  for (const u of UNTERSEITEN) {
    test(`Gestaltung: ${u.titel} (${u.adresse})`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: 'light' });
      await seiteOeffnen(page, u.adresse);
      expect(await verstoesse(page, 'seite'), u.titel).toEqual([]);
    });
  }
});

/** Dialoge, die geprüft werden: Adresse, Weg zum Öffnen. */
const DIALOGE: { was: string; adresse: string; oeffnen: (page: Page) => Promise<void> }[] = [
  {
    was: 'Konto ändern',
    adresse: 'einstellungen&reiter=konten-und-banken',
    oeffnen: (page) => page.locator('[data-konto-verwaltung]').first().click(),
  },
  {
    was: 'Konto hinzufügen',
    adresse: 'einstellungen&reiter=konten-und-banken',
    oeffnen: (page) => page.locator('[data-konto-neu]').click(),
  },
  {
    was: 'Einstellung unter Berechnung',
    adresse: 'einstellungen&reiter=berechnung',
    oeffnen: (page) => page.locator('[data-einstellung="rechnen.mindestreserve_cent"]').click(),
  },
  {
    was: 'Person im Haushalt',
    adresse: 'einstellungen&reiter=haushalt',
    oeffnen: (page) => page.locator('[data-person]').first().click(),
  },
  {
    was: 'Kategorie',
    adresse: 'einstellungen&reiter=kategorien-und-regeln',
    oeffnen: (page) => page.locator('[data-kategorie-zeile]').first().click(),
  },
  {
    was: 'Regel anlegen',
    adresse: 'einstellungen&reiter=kategorien-und-regeln',
    oeffnen: (page) => page.getByRole('button', { name: '+ Regel anlegen' }).click(),
  },
  {
    was: 'Sicherung automatisch',
    adresse: 'einstellungen&reiter=daten-und-sicherung',
    oeffnen: (page) => page.locator('[data-einstellung-am-ort="sicherung.automatisch"]').getByRole('button').click(),
  },
  {
    was: 'Ansichtsfassung speichern',
    adresse: 'einstellungen&reiter=daten-und-sicherung',
    oeffnen: (page) => page.getByRole('button', { name: 'Ansichtsfassung speichern …' }).click(),
  },
  {
    was: 'KI: Anbieter',
    adresse: 'ki&reiter=anbindungen',
    oeffnen: (page) => page.getByRole('button', { name: /^Ändern Anbieter/ }).click(),
  },
  {
    was: 'KI: Schwärzen',
    adresse: 'ki',
    oeffnen: async (page) => {
      const knopf = page.getByRole('region', { name: 'Bevor etwas an die KI geht' }).locator('.abschnitt__knopf');
      if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
      await page.getByRole('button', { name: 'Liste bearbeiten und ausprobieren' }).click();
    },
  },
  {
    was: 'Paperless: Adresse',
    adresse: 'ki&reiter=paperless',
    oeffnen: (page) => page.getByRole('button', { name: /^Ändern Adresse/ }).click(),
  },
  {
    was: 'Ordner: Pfad',
    adresse: 'ki&reiter=ordner',
    oeffnen: (page) => page.getByRole('button', { name: 'Pfad eintragen' }).click(),
  },
  {
    was: 'Darstellung (Haushaltsmenü)',
    adresse: 'einstellungen&reiter=darstellung',
    oeffnen: async () => undefined,
  },
  {
    was: '+ Neu',
    adresse: 'start',
    oeffnen: (page) => page.locator('.kopfleiste').getByRole('button', { name: '+ Neu', exact: true }).click(),
  },
  {
    was: 'Buchung',
    adresse: 'geld&reiter=buchungen',
    oeffnen: (page) => page.locator('[data-buchung-zeile]').first().click(),
  },
  {
    was: 'Vertrag bearbeiten',
    adresse: 'vertraege',
    oeffnen: async (page) => {
      await page.locator('[data-vertrag-zeile]').first().click();
      await page.locator('[data-vertrag-kopf]').getByRole('button', { name: 'Bearbeiten', exact: true }).click();
    },
  },
];

test.describe('Gestaltung je Dialog (hell)', () => {
  for (const d of DIALOGE) {
    test(`Dialog: ${d.was}`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: 'light' });
      await seiteOeffnen(page, d.adresse);
      await d.oeffnen(page);
      await page.locator('dialog[open]').first().waitFor();
      await page.waitForTimeout(150);
      expect(await verstoesse(page, 'dialog'), d.was).toEqual([]);
    });
  }
});
