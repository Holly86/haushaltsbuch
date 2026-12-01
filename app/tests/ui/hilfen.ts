import type { Locator, Page } from '@playwright/test';

/** Öffnet die Vorschau mit den gewünschten Angaben und wartet, bis Schrift und Inhalt da sind. */
export async function oeffne(page: Page, angaben: string): Promise<void> {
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
