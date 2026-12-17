import type { Locator, Page } from '@playwright/test';

/**
 * Leert den Zwischenspeicher des Test-Browsers. Jede Seite der Vorschau lädt die Beispieldaten
 * (viele Megabyte) neu; der Speicher eines Test-Fensters ist begrenzt, und nach etwa zehn
 * Seitenwechseln im selben Test lädt Chrome sonst nichts mehr (ERR_INSUFFICIENT_RESOURCES).
 */
async function zwischenspeicherLeeren(page: Page): Promise<void> {
  try {
    const sitzung = await page.context().newCDPSession(page);
    await sitzung.send('Network.clearBrowserCache');
    await sitzung.detach();
  } catch {
    // Anderer Browser als Chromium: dort gibt es die Grenze nicht.
  }
}

/** Öffnet die Vorschau mit den gewünschten Angaben und wartet, bis Schrift und Inhalt da sind. */
export async function oeffne(page: Page, angaben: string): Promise<void> {
  await zwischenspeicherLeeren(page);
  await page.goto(`/?${angaben}`);
  await page.locator('main').first().waitFor();
  await page.waitForFunction(() => !document.querySelector('main[aria-busy="true"]'));
  await page.evaluate(() => document.fonts.ready);
}

/** Wie `oeffne`, wartet zusätzlich auf die geladenen Zahlen der Seite. */
export async function oeffneSeite(page: Page, seite: string): Promise<void> {
  await oeffne(page, `zustand=offen&seite=${seite}`);
  await page.locator('.datenstand').waitFor();
  if (seite === 'start' || seite === 'konten') {
    await page.locator('[data-kennzahl]').first().waitFor();
  }
  if (seite === 'sicherung') {
    await page.getByRole('button', { name: 'Jetzt sichern' }).waitFor();
  }
}

export const ALLE_SEITEN = [
  'start',
  'eingang',
  'konten',
  'plan',
  'vertraege',
  'besitz',
  'steuern',
  'ki',
  'sicherung',
] as const;

/** Sammelt alle angezeigten Kennzahlen: Name → alle Texte, die dazu auf der Seite stehen. */
export async function kennzahlen(page: Page): Promise<Record<string, string[]>> {
  return page.evaluate(() => {
    const gefunden: Record<string, string[]> = {};
    document.querySelectorAll<HTMLElement>('[data-kennzahl]').forEach((element) => {
      const name = element.dataset.kennzahl ?? '';
      (gefunden[name] ??= []).push((element.textContent ?? '').trim());
    });
    return gefunden;
  });
}

/** Frühere Reiter-Namen, die in der Seitenleiste anders heißen. */
const UNTERSEITEN_TITEL: Record<string, string> = {
  Verträge: 'Alle Verträge',
  'Automatik und Datenschutz': 'KI und Automatik',
  'Anbindung und Kosten': 'Anbindungen',
};

/**
 * Knopf einer Unterseite in der Seitenleiste (früher: Reiter der Seite).
 * Die Gruppe der offenen Seite ist aufgeklappt; für andere Gruppen vorher die Gruppe öffnen.
 */
export function unterseite(page: Page, name: string): Locator {
  return page
    .getByRole('navigation', { name: 'Bereiche' })
    .getByRole('button', { name: UNTERSEITEN_TITEL[name] ?? name, exact: true });
}

/** Klappt eine Menügruppe der Seitenleiste auf (z. B. „geld“), falls sie zu ist. */
export async function gruppeOeffnen(page: Page, kennung: string): Promise<void> {
  const knopf = page.locator(`[data-gruppe="${kennung}"]`);
  if ((await knopf.getAttribute('aria-expanded')) !== 'true') await knopf.click();
}

// ── Schritt 10 · A ──

/** Auswertungen: „Speichern als ▾“ öffnen und einen Punkt wählen (csv, png, svg). */
export async function exportWaehlen(page: Page, art: 'csv' | 'png' | 'svg'): Promise<void> {
  await page.locator('[data-export-menue]').click();
  await page.locator(`[data-export="${art}"]`).click();
}

/** Auswertungen: alle Hinweise zeigen („n weitere Hinweise“ aufklappen) und den Bereich liefern. */
export async function awHinweise(page: Page): Promise<Locator> {
  const bereich = page.locator('[data-aw-hinweise]');
  await bereich.locator('.hw').first().waitFor();
  const weitere = bereich.locator('[data-hinweise-weitere][aria-expanded="false"]');
  if ((await weitere.count()) > 0) await weitere.click();
  return bereich;
}

/** Geld › Buchungen: Auswahl „Person“ im Filter-Menü der Kopfleiste (öffnet das Menü, falls zu). */
export async function kopfPerson(page: Page): Promise<Locator> {
  const menue = page.getByRole('dialog', { name: 'Filter: Person' });
  if ((await menue.count()) === 0) await page.locator('#kopf-kontext [data-kopf-filter]').click();
  return menue.getByLabel('Person');
}

/** Zeichen „vorläufig“ anklicken und das Fensterchen mit der Kurzinfo liefern. */
export async function vorlaeufigInfo(zeichen: Locator): Promise<Locator> {
  await zeichen.locator('button').click();
  return zeichen.getByRole('dialog', { name: 'Warum vorläufig?' });
}
