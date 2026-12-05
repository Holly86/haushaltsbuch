import { expect, test, type Page } from '@playwright/test';
import { kennzahlen, oeffneSeite, unterseite } from './hilfen';

// AP5 · Plan (Monatsblatt) und Geld › Vorschau. Daten: Beispielhaushalt aus dem Kern (vorschau-daten.json).

async function oeffnePlan(page: Page) {
  await oeffneSeite(page, 'plan');
  await page.locator('table.blatt--kopf').waitFor();
}

async function oeffneVorschau(page: Page) {
  await oeffneSeite(page, 'geld&reiter=vorschau');
  await page.locator('.diagramm svg').waitFor();
}

/** Zeigt im Monatsblatt die eingeklappten erledigten Zeilen einer Gruppe („fest“, „umbuchung“ …). */
async function erledigteZeigen(page: Page, gruppe: string) {
  await page.locator(`[data-blatt-gruppe="${gruppe}"]`).getByRole('button', { name: /erledigte zeigen/ }).click();
}

/** Klappt einen Abschnitt (Region mit diesem Namen) auf, falls er zu ist. */
async function abschnittOeffnen(page: Page, name: string) {
  const knopf = page.getByRole('region', { name }).locator('.abschnitt__knopf').first();
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
}

/** Hintergrund eines Eingabefelds nach der Gestaltungsregel (leicht getönt, `--flaeche-feld`). */
async function feldFarbe(page: Page): Promise<string> {
  return page.evaluate(() => {
    const probe = document.createElement('div');
    probe.style.background = 'var(--flaeche-feld)';
    document.body.append(probe);
    const farbe = getComputedStyle(probe).backgroundColor;
    probe.remove();
    return farbe;
  });
}

const monatImKopf = (page: Page) => page.locator('#kopf-kontext [data-monat-titel]');

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(masse.inhalt, `${was}: kein seitliches Überlaufen`).toBeLessThanOrEqual(masse.fenster);
}

test.describe('Bildvergleich Plan und Vorschau', () => {
  test('monatsblatt', async ({ page }) => {
    await oeffnePlan(page);
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('monatsblatt.png', { fullPage: true });
  });

  test('vorschau', async ({ page }) => {
    await oeffneVorschau(page);
    await page.mouse.move(250, 5);
    await expect(page).toHaveScreenshot('vorschau.png', { fullPage: true });
  });

  test('start-mit-frei', async ({ page }) => {
    await oeffneSeite(page, 'start');
    await page.getByRole('button', { name: 'Wie gerechnet?' }).nth(1).click();
    await page.locator('[data-seitenpanel]').waitFor();
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('start-mit-frei.png');
  });

  test('vorschau-12-monate-tom', async ({ page }) => {
    await oeffneVorschau(page);
    await page.getByLabel('Konto', { exact: true }).selectOption({ label: 'Girokonto Tom' });
    await page.getByRole('button', { name: '12 Monate', exact: true }).click();
    await page.mouse.move(250, 5);
    await expect(page.locator('[data-prognose]')).toHaveScreenshot('vorschau-12-monate-tom.png');
  });

  test('vorschau-dunkel-konto', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await oeffneVorschau(page);
    await page.getByLabel('Konto', { exact: true }).selectOption({ label: 'Girokonto Tom' });
    await page.mouse.move(250, 5);
    await expect(page).toHaveScreenshot('vorschau-dunkel-konto.png');
  });
});

test('gleiche Zahl = gleicher Wert: Kontostand heute in Vorschau, Start und Konten', async ({ page }) => {
  const alle: Record<string, Set<string>> = {};
  const merken = (gefunden: Record<string, string[]>) => {
    for (const [name, texte] of Object.entries(gefunden)) {
      const menge = (alle[name] ??= new Set());
      texte.forEach((text) => menge.add(text));
    }
  };
  await oeffneSeite(page, 'start');
  const start = await kennzahlen(page);
  merken(start);
  await oeffneSeite(page, 'konten');
  const konten = await kennzahlen(page);
  merken(konten);

  await oeffneVorschau(page);
  await abschnittOeffnen(page, 'Je Konto: tiefster Stand in 90 Tagen');
  const vorschau = await kennzahlen(page);
  merken(vorschau);
  // Jeder Bereich (Summe und jedes Konto) einmal ansehen.
  const auswahl = page.getByLabel('Konto', { exact: true });
  const werte = await auswahl.locator('option').evaluateAll((liste) => liste.map((o) => (o as HTMLOptionElement).value));
  expect(werte.length).toBeGreaterThan(2);
  for (const wert of werte) {
    await auswahl.selectOption(wert);
    merken(await kennzahlen(page));
  }

  // Die Kontostände der Vorschau sind dieselben Kennzahlen wie in Konten – mit demselben Text.
  const kontostaende = Object.keys(konten).filter((name) => name.startsWith('kontostand:'));
  expect(kontostaende.length).toBeGreaterThan(0);
  for (const name of kontostaende) {
    expect(vorschau[name]?.[0], `${name} steht in der Vorschau`).toBe(konten[name]?.[0]);
    expect(start[name]?.[0], `${name} steht auf dem Start`).toBe(konten[name]?.[0]);
  }
  // „Frei bis zum nächsten Eingang“ auf dem Start = in der Vorschau.
  expect(start['frei_bis_eingang']?.[0]).toBeTruthy();
  expect(vorschau['frei_bis_eingang']?.[0]).toBe(start['frei_bis_eingang']?.[0]);
  for (const [name, texte] of Object.entries(alle)) {
    expect([...texte], `Kennzahl „${name}“ hat überall denselben Text`).toHaveLength(1);
  }
});

test('Monatsblatt: Gruppen aufklappbar, erledigte Zeilen eingeklappt, Summen aus dem Kern', async ({ page }) => {
  await oeffnePlan(page);
  // Einnahmen sind alle erledigt: Gruppe zu, Summen stehen trotzdem in der Kopfzeile.
  const einnahmen = page.locator('[data-blatt-gruppe="einnahmen"]');
  await expect(einnahmen.locator('.abschnitt__knopf')).toHaveAttribute('aria-expanded', 'false');
  await expect(einnahmen).toContainText('alles erledigt');
  await expect(einnahmen.locator('[data-kennzahl$=":plan"]')).toHaveText('5.558,00 €');
  // Feste Ausgaben: offen, nur Abweichung und Offenes sichtbar.
  const fest = page.locator('[data-blatt-gruppe="fest"]');
  await expect(fest.locator('.abschnitt__knopf')).toHaveAttribute('aria-expanded', 'true');
  await expect(fest.getByRole('button', { name: 'Mobilfunk', exact: true })).toBeVisible();
  await expect(fest.getByRole('button', { name: 'Miete', exact: true })).toHaveCount(0);
  await erledigteZeigen(page, 'fest');
  await expect(fest.getByRole('button', { name: 'Miete', exact: true })).toBeVisible();
  await einnahmen.locator('.abschnitt__knopf').click();
  await expect(einnahmen.getByRole('button', { name: /erledigte zeigen/ })).toBeVisible();
  // „Übrig laut Plan“ und „Überschuss bisher“ als Kacheln oben.
  await expect(page.locator('[data-kennzahl$=":plan"]').first()).toBeVisible();
});

test('Monatsblatt: gleiche Kennzahl in Tabelle und Seitenpanel, Monat vor und zurück', async ({ page }) => {
  await oeffnePlan(page);
  await expect(monatImKopf(page)).toHaveText('November 2026');
  await erledigteZeigen(page, 'fest');
  const tabelle = await kennzahlen(page);
  await page.getByRole('button', { name: /^Ist Miete/ }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByText('Hausverwaltung Beispiel')).toBeVisible();
  const imPanel = await kennzahlen(page);
  for (const [name, texte] of Object.entries(imPanel)) {
    expect(new Set(texte).size, `Kennzahl „${name}“`).toBe(1);
    if (tabelle[name]) expect(texte[0]).toBe(tabelle[name]?.[0]);
  }
  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);
  await expect(page.getByRole('button', { name: /^Ist Miete/ })).toBeFocused();

  await page.getByRole('button', { name: 'Monat vor' }).click();
  await expect(monatImKopf(page)).toHaveText('Dezember 2026');
  await expect(page.getByText('Kfz-Versicherung (jährlich)')).toBeVisible();
  await page.getByRole('button', { name: 'Laufender Monat' }).click();
  await expect(monatImKopf(page)).toHaveText('November 2026');
  await page.getByRole('button', { name: 'Monat zurück' }).click();
  await expect(monatImKopf(page)).toHaveText('Oktober 2026');
});

test('Monatsblatt: Planbetrag wird erst beim Anklicken zum Eingabefeld und fragt nach der Reichweite', async ({
  page,
}) => {
  await oeffnePlan(page);
  await erledigteZeigen(page, 'fest');
  // Ruhige Ansicht: zunächst kein Eingabefeld in der Tabelle.
  await expect(page.locator('table.blatt input')).toHaveCount(0);
  await page.getByRole('button', { name: /^Planbetrag Miete ändern/ }).click();
  const feld = page.getByLabel('Planbetrag Miete in Euro');
  await expect(feld).toBeFocused();
  await expect(feld).toHaveValue('1.240,00');
  expect(await feld.evaluate((e) => getComputedStyle(e).backgroundColor)).toBe(await feldFarbe(page));
  // Esc verwirft.
  await page.keyboard.press('Escape');
  await expect(page.locator('table.blatt input')).toHaveCount(0);
  // Ungültige Eingabe: verständlicher Fehler, Feld bleibt.
  await page.getByRole('button', { name: /^Planbetrag Miete ändern/ }).click();
  await feld.fill('viel');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('alert')).toContainText('kein gültiger Betrag');
  // Gültige Eingabe: Rückfrage „nur dieser Monat“ oder „ab jetzt immer“.
  await feld.fill('1.300');
  await page.keyboard.press('Enter');
  const frage = page.getByRole('group', { name: 'Planbetrag ändern' });
  await expect(frage).toContainText('Miete');
  await expect(frage.getByRole('button', { name: 'Nur im November' })).toBeFocused();
  await expect(frage.getByRole('button', { name: 'Ab November dauerhaft' })).toBeVisible();
  await page.mouse.move(700, 895);
  await expect(page).toHaveScreenshot('monatsblatt-frage.png');
  await frage.getByRole('button', { name: 'Abbrechen' }).click();
  await expect(frage).toHaveCount(0);
});

test('Monatsblatt: Planposten im Seitenpanel ansehen und neu anlegen', async ({ page }) => {
  await oeffnePlan(page);
  await erledigteZeigen(page, 'umbuchung');
  await page.getByRole('button', { name: 'Haushaltsgeld Lena', exact: true }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByLabel('Name', { exact: true })).toHaveValue('Haushaltsgeld Lena');
  await expect(panel.getByLabel('Von Konto')).toBeVisible();
  await expect(panel.getByText('ab 01.12.2026: 1.000,00 €')).toBeVisible();
  await expect(panel.getByRole('button', { name: 'Entfällt in diesem Monat' })).toBeVisible();
  // Die Liste bleibt sichtbar, höchstens ein roter Hauptknopf.
  await expect(page.locator('table.blatt--kopf')).toBeVisible();
  expect(await page.locator('.knopf--haupt:visible').count()).toBe(1);
  await page.mouse.move(400, 895);
  await expect(page).toHaveScreenshot('monatsblatt-panel.png', {
    // Auswahlfelder im Dialog zeichnet jede Chrome-Version etwas anders (gemessen 1 %).
    maxDiffPixelRatio: 0.02,
  });
  await page.keyboard.press('Escape');

  await page.getByRole('button', { name: '+ Planposten' }).click();
  await expect(panel.getByRole('heading', { name: 'Neuer Planposten' })).toBeVisible();
  await expect(panel.getByLabel('Gilt ab (Datum)')).toHaveValue('01.11.2026');
  await panel.getByLabel('Art', { exact: true }).selectOption({ label: 'Budget für wechselnde Ausgaben' });
  await expect(panel.getByLabel('Betrag je Monat in €')).toBeVisible();
  await expect(panel.getByLabel('Wie oft')).toHaveCount(0);
  await panel.getByLabel('Art', { exact: true }).selectOption({ label: 'Einnahme' });
  await panel.getByLabel('Das ist ein Gehalt').check();
  await expect(panel.getByLabel('Gehalt von')).toBeVisible();
});

test('Vorschau: Engpass mit Vorschlag, Umschalter Konto und Zeitraum, Tabelle als Alternative', async ({ page }) => {
  await oeffneVorschau(page);
  const engpass = page.locator('[data-engpass]');
  await expect(engpass).toContainText('Girokonto Tom fällt am 02.12. auf −146,80 €');
  await expect(engpass).toContainText('200,00 € von „Tagesgeld“ auf „Girokonto Tom“ umbuchen');
  await expect(engpass).toContainText('spätestens Dienstag, 01.12.2026');
  await expect(engpass.getByRole('button', { name: 'Umbuchung vormerken' })).toBeVisible();
  // Rot ist „Achtung“, kein zweiter Hauptknopf.
  expect(await page.locator('.knopf--haupt:visible').count()).toBe(0);

  // Herkunft jedes Werts in „Nächste Termine“ (Abschnitt, zunächst zu).
  await abschnittOeffnen(page, 'Nächste Termine');
  const termine = page.getByRole('region', { name: 'Nächste Termine' });
  await expect(termine.getByRole('row', { name: /Gehalt Lena/ })).toContainText('erwartet · mit Sicherheit 90 %');
  await expect(termine.getByRole('row', { name: /Miete/ })).toContainText('geplant');
  await expect(termine.getByRole('row', { name: /^01\.12\.–31\.12\. Lebensmittel Gem/ })).toContainText('geschätzt (Budget)');

  // Konto wählen (über die Zeile „Je Konto“); der Engpass steht schon in der Kurzzeile.
  await expect(page.getByRole('region', { name: 'Je Konto: tiefster Stand in 90 Tagen' })).toContainText('Girokonto Tom: Engpass');
  await abschnittOeffnen(page, 'Je Konto: tiefster Stand in 90 Tagen');
  await page.getByRole('button', { name: 'Girokonto Tom →' }).click();
  await expect(page.getByLabel('Konto', { exact: true })).toHaveValue(/^konto:/);
  await expect(page.getByRole('heading', { name: 'Girokonto Tom: Prognose für 3 Monate' })).toBeVisible();
  await expect(page.locator('.diagramm svg')).toContainText('Engpass 02.12.');

  // Diagramm mit der Tastatur ablesen.
  await page.locator('.diagramm svg').focus();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('.aw-zeiger')).toContainText('02.12.2026');
  await expect(page.locator('.aw-zeiger')).toContainText('−146,80 €');

  // Tabelle als Alternative zum Diagramm (3 Monate: Tageswerte).
  await page.getByRole('button', { name: 'Als Tabelle zeigen' }).click();
  await expect(page.getByRole('row', { name: /^02\.12\.2026/ })).toContainText('−146,80 €');

  // 12 Monate: Monatsenden bis heute + 12 Monate.
  await page.getByRole('button', { name: '12 Monate', exact: true }).click();
  const monate = page.getByRole('region', { name: 'Prognose 12 Monate als Tabelle' });
  await expect(monate.getByRole('row')).toHaveCount(14);
  await expect(monate.getByRole('row', { name: /Ende Oktober 2027/ })).toBeVisible();
  await expect(monate.getByRole('row', { name: /Ende November 2027/ })).toBeVisible();
});

test('Vorschau: Prognose in 3, 6, 12 Monaten mit Band, Spanne mit Rechenweg', async ({ page }) => {
  await oeffneVorschau(page);
  const prognose = page.locator('[data-prognose]');
  await expect(prognose.getByRole('heading')).toHaveText('Haushaltskonten zusammen: Prognose für 3 Monate');
  // Drei Stände mit Tag und Spanne – der Wert öffnet den Rechenweg.
  const drei = prognose.locator('[data-kennzahl="prognose:3"]');
  await expect(drei).toHaveText('12.257,67 €');
  await expect(prognose).toContainText('am 28.02.2027');
  await expect(prognose).toContainText('am 30.11.2027');
  await prognose.locator('[data-kennzahl="prognose:3:unten"]').click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('Schätzungen 10 % höher');
  await page.keyboard.press('Escape');
  await prognose.getByRole('button', { name: /^In 12 Monaten: / }).click();
  await expect(panel.locator('.rechenweg')).toContainText('Erwartete Eingänge bis 30.11.2027');
  await page.keyboard.press('Escape');
  // Legende nennt Linie und Band; Erklärung hinter „?“.
  await expect(prognose.locator('.legende')).toContainText('Spanne: Schätzungen ± 10 %, Gehälter voll');
  await prognose.getByRole('button', { name: /Linie und Band/ }).click();
  await expect(page.getByText(/Das Band zeigt, wie es aussieht/)).toBeVisible();
  await page.keyboard.press('Escape');
  // Umschalten: 6 Monate bis 30.05.2027, Tastatur ans Ende.
  await prognose.getByRole('button', { name: '6 Monate', exact: true }).click();
  await expect(prognose.getByRole('button', { name: '6 Monate', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await expect(prognose.locator('svg')).toContainText('30.05.2027');
  await prognose.locator('svg').focus();
  await page.keyboard.press('End');
  await expect(page.locator('.aw-zeiger')).toContainText('30.05.2027');
  await expect(page.locator('.aw-zeiger')).toContainText('Spanne: 16.214,71 € bis 20.611,29 €');
  // Kein roter Hauptknopf auf der Seite.
  expect(await page.locator('.knopf--haupt:visible').count()).toBe(0);
});

test('Plan und Vorschau laufen bei 900 px nicht seitlich über, auch mit Panel', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 800 });
  await oeffnePlan(page);
  await ohneUeberlauf(page, 'plan');
  await erledigteZeigen(page, 'fest');
  await page.getByRole('button', { name: 'Miete', exact: true }).click();
  await page.locator('[data-seitenpanel]').waitFor();
  await ohneUeberlauf(page, 'plan mit Panel');
  await oeffneVorschau(page);
  await ohneUeberlauf(page, 'vorschau');
  await page.getByRole('button', { name: '12 Monate', exact: true }).click();
  await page.getByRole('button', { name: 'Als Tabelle zeigen' }).click();
  await ohneUeberlauf(page, 'vorschau 12 Monate');
});

test('nur zum Ansehen: Ändern wird mit klarem Text abgelehnt', async ({ page }) => {
  await page.goto('/?zustand=offen&nurlesen=1&seite=plan');
  await page.locator('table.blatt--kopf').waitFor();
  await erledigteZeigen(page, 'fest');
  await page.getByRole('button', { name: /^Planbetrag Miete ändern/ }).click();
  await page.getByLabel('Planbetrag Miete in Euro').fill('1.300');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('alert')).toContainText('nur zum Ansehen');
});

// ── Schritt 2 · P1 Planen: Rücklagen, Was wäre wenn, Ziele ──

async function oeffneReiter(page: Page, reiter: string, warteAuf: string) {
  await oeffneSeite(page, `plan&reiter=${encodeURIComponent(reiter)}`);
  await page.locator(warteAuf).first().waitFor();
}

const oeffneRuecklagen = (page: Page) => oeffneReiter(page, 'rücklagen', '.topf-tabelle');
const oeffneWasWaere = (page: Page) => oeffneReiter(page, 'was-wäre-wenn', '.szenario-zeile');
const oeffneZiele = (page: Page) => oeffneReiter(page, 'ziele', '[data-ziel]');

test.describe('Bildvergleich Planen', () => {
  test('ruecklagen', async ({ page }) => {
    await oeffneRuecklagen(page);
    await page.mouse.move(700, 895);
    await expect(page).toHaveScreenshot('ruecklagen.png', { fullPage: true });
  });

  test('ruecklagen-panel', async ({ page }) => {
    await oeffneRuecklagen(page);
    await page.getByRole('button', { name: 'Urlaub Sommer 2027' }).click();
    await page.locator('[data-seitenpanel]').getByLabel('Name', { exact: true }).waitFor();
    await page.mouse.move(400, 895);
    await expect(page).toHaveScreenshot('ruecklagen-panel.png');
  });

  test('was-waere-wenn', async ({ page }) => {
    await oeffneWasWaere(page);
    await page.getByRole('button', { name: 'Prüfen' }).click();
    await page.locator('.leisten-variante').first().waitFor();
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('was-waere-wenn.png', { fullPage: true });
  });

  test('was-waere-wenn-szenario-dunkel', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await oeffneWasWaere(page);
    await page.locator('.szenario-zeile').click();
    await page.locator('[data-szenario-wirkung]').waitFor();
    await page.mouse.move(400, 895);
    await expect(page).toHaveScreenshot('was-waere-wenn-szenario-dunkel.png');
  });

  test('was-waere-wenn-frage-dunkel', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await oeffneSeite(page, 'plan&reiter=was-wäre-wenn&szenario=planki');
    await page.getByRole('button', { name: 'Was, wenn die Miete ab März 80 € steigt?' }).click();
    await page.locator('[data-szenario-antwort]').waitFor();
    await page.mouse.move(700, 5);
    await expect(page.locator('[data-szenario-frage]')).toHaveScreenshot('was-waere-wenn-frage-dunkel.png');
  });

  test('ziele', async ({ page }) => {
    await oeffneZiele(page);
    await page.mouse.move(700, 5);
    await expect(page).toHaveScreenshot('ziele.png', { fullPage: true });
  });
});

test('Plan: vier Unterseiten, Adresse wählt die Unterseite, Wechsel mit der Tastatur', async ({ page }) => {
  await oeffnePlan(page);
  const unterseiten = page.locator('#leiste-gruppe-plan button');
  await expect(unterseiten).toHaveText(['Monatsblatt', 'Rücklagen', 'Was wäre wenn', 'Ziele']);
  await expect(unterseite(page, 'Monatsblatt')).toHaveAttribute('aria-current', 'page');
  await unterseite(page, 'Rücklagen').focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('.topf-tabelle')).toBeVisible();
  await unterseite(page, 'Ziele').click();
  await expect(page.getByRole('region', { name: 'Sparziele' })).toBeVisible();
  // Sprung-Knopf „Rücklagen →“ führt zum Reiter Rücklagen.
  await page.getByRole('region', { name: 'Sparziele' }).getByRole('button', { name: 'Rücklagen →' }).click();
  await expect(page.locator('.topf-tabelle')).toBeVisible();
  await oeffneWasWaere(page);
  await expect(unterseite(page, 'Was wäre wenn')).toHaveAttribute('aria-current', 'page');
});

test('gleiche Zahl = gleicher Wert: Rücklagen, Ziele, Vorschau und Start', async ({ page }) => {
  const alle: Record<string, Set<string>> = {};
  const merken = (gefunden: Record<string, string[]>) => {
    for (const [name, texte] of Object.entries(gefunden)) {
      const menge = (alle[name] ??= new Set());
      texte.forEach((text) => menge.add(text));
    }
  };
  await oeffneSeite(page, 'start');
  const start = await kennzahlen(page);
  merken(start);
  await oeffneRuecklagen(page);
  const ruecklagen = await kennzahlen(page);
  merken(ruecklagen);
  // Frei bis zum nächsten Eingang: dieselbe Kennzahl wie auf dem Start.
  expect(ruecklagen['frei_bis_eingang']?.[0]).toBeTruthy();
  expect(ruecklagen['frei_bis_eingang']?.[0]).toBe(start['frei_bis_eingang']?.[0]);
  expect(ruecklagen['ruecklagen_gebunden']?.[0]).toBe('3.328,40 €');
  // Im Seitenpanel jedes Topfs stehen dieselben Zahlen wie in der Tabelle.
  for (const name of ['Kfz-Versicherung', 'Urlaub Sommer 2027', 'Notgroschen', 'Neue Waschmaschine']) {
    await page.getByRole('button', { name, exact: true }).click();
    await page.locator('[data-seitenpanel] .rechenweg').first().waitFor();
    merken(await kennzahlen(page));
    await page.keyboard.press('Escape');
    await expect(page.getByRole('button', { name, exact: true })).toBeFocused();
  }
  // „Wie gerechnet?“ der Summe: die vier Töpfe.
  await page.getByRole('button', { name: 'Wie gerechnet?' }).first().click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.locator('.rechenweg li')).toHaveCount(5);
  merken(await kennzahlen(page));
  await page.keyboard.press('Escape');

  await oeffneZiele(page);
  const ziele = await kennzahlen(page);
  merken(ziele);
  expect(ziele['ruecklage:2:reserviert']?.[0]).toBe(ruecklagen['ruecklage:2:reserviert']?.[0]);
  await abschnittOeffnen(page, 'Vermögen und Schulden je Monatsende');
  merken(await kennzahlen(page));
  await page.getByRole('button', { name: 'November 2026' }).click();
  await expect(page.locator('[data-seitenpanel] .rechenweg')).toHaveCount(3);
  merken(await kennzahlen(page));
  await page.keyboard.press('Escape');

  // Geld › Vorschau zeigt, was zweckgebunden ist – dieselbe Zahl.
  await oeffneVorschau(page);
  const vorschau = await kennzahlen(page);
  merken(vorschau);
  expect(vorschau['ruecklagen_gebunden']?.[0]).toBe(ruecklagen['ruecklagen_gebunden']?.[0]);
  // Der Rechenweg von „Frei bis zum nächsten Eingang“ (Klick auf den Wert) nennt das Zweckgebundene.
  const frei = page.getByRole('region', { name: 'Kennzahlen' });
  await frei.getByRole('button', { name: /^Frei bis zum nächsten Eingang/ }).click();
  await expect(page.locator('[data-seitenpanel] .rechenweg')).toContainText('zweckgebunden: Notgroschen');
  merken(await kennzahlen(page));
  await page.keyboard.press('Escape');
  await page.getByLabel('Konto', { exact: true }).selectOption({ label: 'Tagesgeld' });
  merken(await kennzahlen(page));
  await page.getByRole('button', { name: 'Rücklagen →' }).click();
  await expect(page.locator('.topf-tabelle')).toBeVisible();

  // Was wäre wenn: „heute geplant“ sind die echten Kennzahlen, „im Szenario“ eigene.
  await oeffneWasWaere(page);
  await page.locator('.szenario-zeile').click();
  await page.locator('[data-szenario-wirkung]').waitFor();
  const szenario = await kennzahlen(page);
  merken(szenario);
  expect(szenario['frei_bis_eingang']?.[0]).toBe(start['frei_bis_eingang']?.[0]);
  expect(szenario['szenario:1:frei_bis_eingang']?.[0]).toBe('300,71 €');

  for (const [name, texte] of Object.entries(alle)) {
    expect([...texte], `Kennzahl „${name}“ hat überall denselben Text`).toHaveLength(1);
  }
});

test('Rücklagen: Stand je Topf, Seitenpanel mit weißen Feldern, neu anlegen', async ({ page }) => {
  await oeffneRuecklagen(page);
  const tabelle = page.locator('.topf-tabelle');
  await expect(tabelle.getByRole('row', { name: /Urlaub Sommer 2027/ })).toContainText('Zuführung reicht nicht');
  await expect(tabelle.getByRole('row', { name: /Urlaub Sommer 2027/ })).toContainText('225,00 €');
  await expect(tabelle.getByRole('row', { name: /Kfz-Versicherung/ })).toContainText('15.12.2026');
  await expect(tabelle.getByRole('row', { name: /Notgroschen/ })).toContainText('ohne Termin');
  // Kein roter Hauptknopf nötig; Rot bleibt für „Achtung“.
  expect(await page.locator('.knopf--haupt:visible').count()).toBe(0);

  await page.getByRole('button', { name: 'Neue Waschmaschine' }).click();
  const panel = page.locator('[data-seitenpanel]');
  const ziel = panel.getByLabel('Ziel in € (leer = ohne Ziel)');
  await expect(ziel).toHaveValue('700,00');
  expect(await ziel.evaluate((e) => getComputedStyle(e).backgroundColor)).toBe(await feldFarbe(page));
  await expect(panel.getByLabel('Fällig am (leer = ohne Termin)')).toHaveValue('31.03.2027');
  await expect(panel.getByLabel('Schon reserviert in € (Stand heute)')).toHaveValue('350,00');
  await expect(panel.getByText('Nötig je Einzahltermin')).toBeVisible();
  await expect(tabelle).toBeVisible();
  // Zahlung aus der Rücklage zuordnen (in der Vorschau nur nachgespielt).
  await panel.getByRole('button', { name: 'Aus Rücklage bezahlt' }).first().click();
  await expect(panel.getByRole('status')).toContainText('Vorschau');
  // Löschen fragt in der Mitte nach.
  await panel.getByRole('button', { name: 'Löschen' }).click();
  const frage = page.locator('dialog.fenster');
  await expect(frage).toContainText('gilt wieder als frei');
  await frage.getByRole('button', { name: 'Abbrechen' }).click();
  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);

  await page.getByRole('button', { name: '+ Rücklage' }).click();
  await expect(panel.getByRole('heading', { name: 'Neue Rücklage' })).toBeVisible();
  await panel.getByRole('button', { name: 'Rücklage anlegen' }).click();
  // Ohne Namen wird nicht gespeichert (Pflichtfeld).
  await expect(panel.getByRole('status')).toHaveCount(0);
  await panel.getByLabel('Name', { exact: true }).fill('Fahrrad');
  await panel.getByLabel('Wofür').selectOption({ label: 'Anschaffung' });
  await panel.getByRole('button', { name: 'Rücklage anlegen' }).click();
  await expect(panel.getByRole('status')).toContainText('Vorschau');
});

test('Was wäre wenn: Leisten mit Ampel und Rechenweg, Szenario mit Wirkung in Sätzen', async ({ page }) => {
  await oeffneWasWaere(page);
  // Leisten wir uns das? – drei Varianten wie im Entwurf.
  await page.getByRole('button', { name: 'Prüfen' }).click();
  const varianten = page.locator('.leisten-variante');
  await expect(varianten).toHaveCount(3);
  await expect(varianten.nth(0)).toContainText('Einmalig am 05.12.');
  await expect(varianten.nth(0)).toContainText('nicht tragbar');
  await expect(varianten.nth(0).getByRole('button', { name: 'Als Plan übernehmen' })).toHaveCount(0);
  await expect(varianten.nth(1)).toContainText('Einmalig ab 15.12.');
  await expect(varianten.nth(1)).toContainText('tragbar, aber knapp');
  await expect(varianten.nth(2)).toContainText('12 Raten ohne Zinsen');
  await varianten.nth(0).getByRole('button', { name: 'Wie gerechnet?' }).click();
  await expect(varianten.nth(0).locator('.rechenweg')).toContainText('zweckgebunden: Notgroschen');
  await expect(varianten.nth(0).locator('.rechenweg')).toContainText('Mindestreserve');
  // Übernehmen nur nach Rückfrage in der Mitte.
  await varianten.nth(2).getByRole('button', { name: 'Als Plan übernehmen' }).click();
  await expect(page.getByRole('dialog')).toContainText('Bezahlt wird dadurch nichts');
  await page.getByRole('dialog').getByRole('button', { name: 'Abbrechen' }).click();

  // Gespeichertes Szenario: Wirkung in Sätzen, Herkunft „simuliert“.
  const zeile = page.locator('.szenario-zeile');
  await expect(zeile).toContainText('Gehalt später, mehr sparen');
  await expect(zeile).toContainText('„Frei bis zum nächsten Eingang“ sinkt von 656,41 € auf 300,71 €.');
  await expect(zeile).toContainText('Engpass entsteht');
  await expect(zeile).toContainText('simuliert');
  await zeile.click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.getByLabel('Name des Szenarios')).toHaveValue('Gehalt später, mehr sparen');
  await expect(panel).toContainText('Gehalt Lena: Der nächste Termin kommt 10 Tage später');
  const gemeinschaft = panel.locator('[data-wirkung="1"]');
  await expect(gemeinschaft).toContainText('Gemeinschaftskonto');
  await expect(gemeinschaft).toContainText('−138,15 €');
  await gemeinschaft.getByRole('button', { name: 'Wie gerechnet?' }).click();
  await expect(gemeinschaft.locator('.rechenweg')).toHaveCount(6);
  await panel.getByRole('button', { name: /Geänderte Zahlungen der nächsten 90 Tage/ }).click();
  await expect(panel).toContainText('25.12. · Girokonto Lena · simuliert');
  // Übernehmen fragt ausdrücklich nach; „Szenario speichern“ ist der eine rote Knopf in der Fußleiste.
  await expect(panel.locator('.dialog__fuss .knopf--haupt')).toHaveText('Szenario speichern');
  await panel.getByRole('button', { name: 'In den Plan übernehmen' }).click();
  const frage = page.locator('dialog.fenster');
  await expect(frage).toContainText('in den echten Plan eingetragen');
  await frage.getByRole('button', { name: 'Abbrechen' }).click();
  // Änderung hinzufügen: Formular je Art; gerechnet wird nur im Programm.
  await panel.getByRole('button', { name: '+ Änderung' }).click();
  await panel.getByLabel('Art der Änderung').selectOption({ label: 'Einmalige Ausgabe oder Einnahme' });
  await expect(panel.getByLabel('Wofür')).toBeVisible();
  await expect(panel.getByLabel('Am', { exact: true })).toHaveValue('30.11.2026');
  await panel.getByLabel('Art der Änderung').selectOption({ label: 'Jeden Monat zusätzlich sparen' });
  await expect(panel.getByLabel('Auf Konto')).toBeVisible();
  await panel.getByLabel('Art der Änderung').selectOption({ label: 'Ein Posten fällt weg' });
  await panel.getByLabel('nur in diesem einen Monat').check();
  await expect(panel.getByLabel('In diesem Monat')).toBeVisible();
  await panel.getByRole('button', { name: 'Hinzufügen und rechnen' }).click();
  await expect(panel.getByRole('alert')).toContainText('Neu gerechnet wird nur im Programm');
  await page.keyboard.press('Escape');
  await expect(zeile).toBeFocused();

  // Neues Szenario: beginnt mit dem Formular für die erste Änderung.
  await page.getByRole('button', { name: '+ Szenario' }).click();
  await expect(panel.getByRole('heading', { name: 'Neues Szenario' })).toBeVisible();
  await expect(panel.getByLabel('Tage später (mit Minus: früher)')).toHaveValue('30');
  await expect(panel.getByRole('button', { name: 'Szenario speichern' })).toBeDisabled();
});

test('Rücklagen: Jahres- und Quartalszahlungen mit Monatsbetrag, Soll, Stand und Lücke', async ({ page }) => {
  await oeffneRuecklagen(page);
  const bereich = page.getByRole('region', { name: 'Jahres- und Quartalszahlungen' });
  await expect(bereich).toContainText('1 mit Lücke');
  await expect(bereich.locator('[data-kennzahl="jahreszahlungen:monatlich"]')).toHaveText('47,74 €');
  const kfz = bereich.getByRole('row', { name: /Kfz-Versicherung \(jährlich\)/ });
  await expect(kfz).toContainText('aus dem Vertrag „Kfz-Versicherung“');
  await expect(kfz).toContainText('34,40 €');
  await expect(kfz).toContainText('im Plan');
  const sport = bereich.getByRole('row', { name: /Sportverein/ });
  await expect(sport).toContainText('30.10.2027');
  await expect(sport).toContainText('keine Rücklage');
  // Jede Zahl öffnet ihren Rechenweg.
  await sport.getByRole('button', { name: /^Sollte jetzt zurückgelegt sein/ }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel.locator('.rechenweg')).toContainText('kommt noch dazu: 11 × 13,34 €');
  await page.keyboard.press('Escape');
  // „Rücklage anlegen“ öffnet das Formular vorbelegt; gebucht wird nichts.
  await sport.getByRole('button', { name: 'Rücklage anlegen' }).click();
  await expect(panel.getByLabel('Name', { exact: true })).toHaveValue('Sportverein (jährlich)');
  await expect(panel.getByLabel('Ziel in € (leer = ohne Ziel)')).toHaveValue('160,00');
  await panel.getByRole('button', { name: 'Rücklage anlegen' }).click();
  await expect(panel.getByRole('status')).toContainText('Vorschau');
  await page.keyboard.press('Escape');
  // Die Rücklage der Kfz-Versicherung öffnet sich aus der Zeile.
  await kfz.getByRole('button', { name: 'Rücklage →' }).click();
  await expect(panel.getByLabel('Name', { exact: true })).toHaveValue('Kfz-Versicherung');
});

test('Was wäre wenn als Frage: ohne KI nach Stichworten, mit KI übersetzt, Vergleich und Übernehmen nur auf Klick', async ({ page }) => {
  await oeffneWasWaere(page);
  const frage = page.locator('[data-szenario-frage]');
  await expect(frage.locator('[data-ki-hinweis]')).toContainText('Ohne KI');
  // Der eine rote Hauptknopf der Seite.
  expect(await page.locator('.knopf--haupt:visible').count()).toBe(1);
  await frage.getByLabel('Was wäre, wenn …?').fill('Was, wenn die Miete ab März 80 € steigt?');
  await frage.getByLabel('Was wäre, wenn …?').press('Enter');
  const antwort = frage.locator('[data-szenario-antwort="stichworte"]');
  await expect(antwort).toContainText('nach Stichworten');
  await expect(antwort).toContainText('Miete ab März 2027: 1.320,00 € statt 1.240,00 €');
  await expect(antwort).toContainText('wirkt erst nach 90 Tagen');
  // Vergleich: vorher die echten Kennzahlen, nachher eigene.
  await expect(antwort.locator('[data-kennzahl="frei_bis_eingang"]')).toHaveText('656,41 €');
  await expect(antwort.locator('[data-kennzahl="prognose:12"]')).toHaveText('25.916,45 €');
  await expect(antwort.locator('[data-kennzahl="szenario:entwurf:prognose:12"]')).toHaveText('25.196,45 €');
  await antwort.locator('[data-kennzahl="szenario:entwurf:prognose:12"]').click();
  await expect(page.locator('[data-seitenpanel] .rechenweg')).toBeVisible();
  await page.keyboard.press('Escape');
  // Speichern nur auf Klick (in der Vorschau nachgespielt).
  await antwort.getByRole('button', { name: 'Als Szenario speichern' }).click();
  await expect(antwort.getByRole('status').last()).toContainText('Vorschau');
  // Anpassen öffnet das Szenario im Dialog, vorbelegt mit der erkannten Änderung.
  await antwort.getByRole('button', { name: 'Im Szenario anpassen →' }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('Miete ab März 2027: 1.320,00 € statt 1.240,00 €');
  await expect(panel.locator('[data-szenario-wirkung]')).toContainText('In 12 Monaten');
  await page.keyboard.press('Escape');
  // Unbekannte Frage: ehrlicher Satz, kein Szenario.
  await frage.getByLabel('Was wäre, wenn …?').fill('Was ist mit dem Wetter?');
  await frage.getByRole('button', { name: 'Durchrechnen' }).click();
  await expect(frage.locator('[data-szenario-antwort]')).toContainText('Beispielfragen');
  await expect(frage.getByRole('button', { name: 'Als Szenario speichern' })).toHaveCount(0);

  // Mit (nachgespielter) KI: unordentliche Antwort, vom Kern geprüft und gerechnet.
  await oeffneSeite(page, 'plan&reiter=was-wäre-wenn&szenario=planki');
  await page.locator('[data-szenario-frage]').waitFor();
  await expect(frage.locator('[data-ki-hinweis]')).toContainText('Die KI übersetzt');
  await frage.getByRole('button', { name: 'Was, wenn wir ab Januar jeden Monat 100 € sparen?' }).click();
  const ki = frage.locator('[data-szenario-antwort="ki"]');
  await expect(ki).toContainText('von der KI übersetzt');
  await expect(ki).toContainText('„Mehr sparen ab Januar“');
  await expect(ki).toContainText('Zusätzlich sparen: ab Januar 2027 jeden Monat 100,00 € zurücklegen (Gemeinschaftskonto → Tagesgeld)');
});

test('Ziele: Sparziele mit Zieldatum, Notfallreserve in Monaten, Verlauf mit Herkunft', async ({ page }) => {
  await oeffneZiele(page);
  const notfall = page.locator('[data-notfall]');
  await expect(notfall).toContainText('0,5 Monate');
  await expect(notfall).toContainText('Ziel: 3 Monate');
  await notfall.getByRole('button', { name: 'Wie gerechnet?' }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('Kfz-Versicherung (jährlich) (412,80 € jährlich, Monatsanteil)');
  await page.keyboard.press('Escape');
  const urlaub = page.locator('[data-ziel="2"]');
  await expect(urlaub).toContainText('Mit 150,00 € im Monat erreicht am 01.11.2027.');
  await abschnittOeffnen(page, 'Vermögen und Schulden je Monatsende');
  const verlauf = page.getByRole('region', { name: 'Vermögen und Schulden je Monatsende' });
  await expect(verlauf.getByRole('row', { name: /Oktober 2026/ })).toContainText('gebucht');
  await expect(verlauf.getByRole('row', { name: /Dezember 2026/ })).toContainText('erwartet');
});

test('Planen läuft bei 900 px nicht seitlich über, auch mit Panel', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 800 });
  await oeffneRuecklagen(page);
  await ohneUeberlauf(page, 'rücklagen');
  await page.getByRole('button', { name: 'Notgroschen' }).click();
  await page.locator('[data-seitenpanel]').waitFor();
  await ohneUeberlauf(page, 'rücklagen mit Panel');
  await oeffneWasWaere(page);
  await page.getByRole('button', { name: 'Prüfen' }).click();
  await page.locator('.leisten-variante').first().waitFor();
  await ohneUeberlauf(page, 'was wäre wenn');
  await page.locator('.szenario-zeile').click();
  await page.locator('[data-szenario-wirkung]').waitFor();
  await ohneUeberlauf(page, 'szenario');
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Was, wenn das Gehalt von Lena 10 Tage später kommt?' }).click();
  await page.locator('[data-szenario-antwort]').waitFor();
  await ohneUeberlauf(page, 'was wäre wenn mit Frage');
  await oeffneZiele(page);
  await ohneUeberlauf(page, 'ziele');
});

// ═══════════════════════ Review 4 · Plan, Prognose ═══════════════════════

/** Tabellen, die in ihrem Kasten seitlich abgeschnitten sind (scrollWidth > clientWidth). */
async function abgeschnitteneTabellen(page: Page): Promise<string[]> {
  return page.evaluate(() =>
    [...document.querySelectorAll<HTMLElement>('main .schiebekasten')]
      .filter((k) => k.getClientRects().length > 0 && k.scrollWidth > k.clientWidth + 1)
      .map((k) => `${k.getAttribute('aria-label') ?? k.className}: ${k.scrollWidth} > ${k.clientWidth}`),
  );
}

test('Review 4: Rücklagen und Monatsblatt bei 900 px ohne abgeschnittene Spalten und Knöpfe', async ({ page }) => {
  for (const modus of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme: modus });
    await page.setViewportSize({ width: 900, height: 800 });
    await oeffneRuecklagen(page);
    await abschnittOeffnen(page, 'Jahres- und Quartalszahlungen');
    expect(await abgeschnitteneTabellen(page), `Rücklagen ${modus}`).toEqual([]);
    // Konto und Fälligkeit stehen schmal unter Name bzw. Betrag – nichts geht verloren.
    const topf = page.getByRole('region', { name: 'Rücklagen' }).getByRole('row', { name: /Kfz-Versicherung/ });
    await expect(topf).toContainText('Tagesgeld');
    await expect(topf).toContainText('15.12.2026');
    const anlegen = page.getByRole('button', { name: 'Rücklage anlegen' });
    await anlegen.scrollIntoViewIfNeeded();
    await expect(anlegen).toBeInViewport({ ratio: 1 });
    const kasten = await page.getByRole('region', { name: 'Jahres- und Quartalszahlungen' }).boundingBox();
    const knopf = await anlegen.boundingBox();
    expect(knopf!.x + knopf!.width).toBeLessThanOrEqual(kasten!.x + kasten!.width);
    await expect(page.getByRole('region', { name: 'Jahres- und Quartalszahlungen' })).toContainText('am 30.10.2027');

    await oeffnePlan(page);
    expect(await abgeschnitteneTabellen(page), `Monatsblatt ${modus}`).toEqual([]);
    const mobil = page.locator('.blatt__zeile', { hasText: 'Mobilfunk' });
    await expect(mobil.locator('.blatt__konto-schmal')).toBeVisible();
    await expect(mobil.locator('.blatt__konto-schmal')).toHaveText('Girokonto Tom');
    // Der Stand ist ganz zu lesen (bricht um statt abgeschnitten zu werden).
    const stand = mobil.locator('.pille');
    expect(await stand.evaluate((e) => e.scrollWidth <= e.clientWidth + 1)).toBe(true);
  }
});

test('Review 4: breit bleiben Konto und Fälligkeit eigene Spalten', async ({ page }) => {
  await oeffneRuecklagen(page);
  await expect(page.getByRole('region', { name: 'Rücklagen' }).getByRole('columnheader', { name: 'Konto' })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Rücklagen' }).getByRole('columnheader', { name: 'Fällig' })).toBeVisible();
  await expect(page.locator('.plan-nur-schmal').first()).toBeHidden();
  await expect(page.locator('.topf-art.plan-nur-schmal').first()).toBeHidden();
  await oeffnePlan(page);
  await expect(page.locator('.blatt__konto-schmal').first()).toBeHidden();
});

test('Review 4: Engpass-Karte nennt den tiefsten Stand, der Vorschlag sagt im Rechenweg, woran er bemessen ist', async ({
  page,
}) => {
  await oeffneVorschau(page);
  const engpass = page.locator('[data-engpass]');
  await expect(engpass).toContainText('Am tiefsten am 25.12.: −186,79 €');
  await engpass.getByRole('button', { name: /Vorschlag: Umbuchung auf „Girokonto Tom“: 200,00 €/ }).click();
  const panel = page.locator('[data-seitenpanel]');
  await expect(panel).toContainText('Tiefster Stand am 25.12.2026 (−186,79 €) auf 0,00 € bringen');
  await expect(panel).toContainText('aufgerundet auf volle 50 €');
  await expect(panel).toContainText('Danach am 25.12. noch 13,21 €');
  await expect(panel).toContainText('Mindestreserve');
  await page.keyboard.press('Escape');
  // Erste Zeile der Tabelle: heute nach den Terminen von heute (nicht „Ende November“).
  await page.getByRole('button', { name: 'Als Tabelle zeigen' }).click();
  await page.getByRole('button', { name: '12 Monate', exact: true }).click();
  const tabelle = page.getByRole('region', { name: 'Prognose 12 Monate als Tabelle' });
  await expect(tabelle.getByRole('row').nth(1)).toContainText('Heute, Ende November 2026 – nach den Terminen von heute');
  await page.getByRole('button', { name: '3 Monate', exact: true }).click();
  await expect(page.getByRole('region', { name: 'Prognose 3 Monate als Tabelle' }).getByRole('row').nth(1)).toContainText(
    'Heute, 30.11.2026 – nach den Terminen von heute',
  );
});

test('Review 4: späterer Engpass (Vorschau-Szenario „spaet“) in Karte und Diagramm', async ({ page }) => {
  await oeffneSeite(page, 'geld&reiter=vorschau&szenario=spaet');
  const spaeter = page.locator('[data-engpass-spaeter]');
  await expect(spaeter).toContainText('Später');
  await expect(spaeter).toContainText('Gemeinschaftskonto fällt am 17.04. auf −289,09 €');
  await expect(spaeter).toContainText('Am tiefsten am 21.04.: −498,41 €');
  await expect(spaeter).toContainText('von „Tagesgeld“ auf „Gemeinschaftskonto“ umbuchen');
  await expect(spaeter).toContainText('spätestens Donnerstag, 15.04.2027');
  await page.getByLabel('Konto', { exact: true }).selectOption({ label: 'Gemeinschaftskonto' });
  await page.getByRole('button', { name: '12 Monate', exact: true }).click();
  await expect(page.locator('[data-prognose] svg')).toContainText('Engpass 17.04.');
  await page.mouse.move(250, 5);
  await expect(page).toHaveScreenshot('vorschau-spaeter-engpass.png', { fullPage: true });
});

test('Review 4: Was wäre wenn – je Konto ein Satz, zeitlich geordnet; Sparen ohne KI wie mit KI', async ({ page }) => {
  await oeffneWasWaere(page);
  const zeile = page.locator('.szenario-zeile');
  const saetze = zeile.locator('span').filter({ hasText: /^Gemeinschaftskonto:/ });
  await expect(saetze).toHaveCount(1);
  await expect(saetze).toHaveText(
    'Gemeinschaftskonto: Engpass ab 20.02. (−11,80 €), tiefster Stand −138,15 € am 21.02. statt 126,36 € am 21.12., danach erneut Engpass ab 19.03. (−26,97 €), in 12 Monaten 707,90 € statt 2.907,90 €.',
  );
  await page.getByRole('button', { name: 'Was, wenn wir ab Januar jeden Monat 100 € sparen?' }).click();
  const antwort = page.locator('[data-szenario-antwort]');
  await expect(antwort).toContainText('Gemeinschaftskonto → Tagesgeld');
  await expect(antwort).not.toContainText('keine Änderung in 12 Monaten');
  await expect(antwort).toContainText('1.100,00 € zusätzlich zurückgelegt');
});
