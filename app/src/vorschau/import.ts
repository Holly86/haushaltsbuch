// Vorschau-Antworten von AP1 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/import.rs.

import type { ImportBefehle, ImportErgebnis, Spaltenprobe, Spaltenvorschlag, Zuordnung } from '../vertrag/import';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

function gleich(a: Zuordnung, b: Zuordnung): boolean {
  return (Object.keys(a) as (keyof Zuordnung)[]).every((k) => (a[k] ?? null) === (b[k] ?? null));
}

async function vorschlag(): Promise<Spaltenvorschlag> {
  const { daten } = await vorschauOffen();
  const v = daten['import_spaltenvorschlag'] as Spaltenvorschlag | undefined;
  if (!v) throw fehler('sonstiges', 'Die Beispieldaten für die Spaltenzuordnung fehlen.');
  return v;
}

export const antworten: TeilAntworten<ImportBefehle> = {
  async import_spalten_vorschlag() {
    return vorschlag();
  },

  async import_spalten_probe(args): Promise<Spaltenprobe> {
    const v = await vorschlag();
    if (gleich(args.zuordnung, v.zuordnung)) return v.probe;
    // Pflichtspalten abgewählt: vom Kern vorbereitete Antworten.
    const z = args.zuordnung;
    const ohneDatum = z.datum === null;
    const ohneBetrag = z.betrag === null && z.soll === null && z.haben === null;
    if (ohneDatum || ohneBetrag) {
      const schluessel = ohneDatum && ohneBetrag ? 'ohne_beides' : ohneDatum ? 'ohne_datum' : 'ohne_betrag';
      const { daten } = await vorschauOffen();
      const p = daten[`import_probe_${schluessel}`] as Spaltenprobe | undefined;
      if (p) return p;
    }
    // Ohne Programmkern kann die Vorschau nicht neu lesen – ehrlich sagen statt etwas zu erfinden.
    return {
      zeilen: [],
      lesbar: 0,
      fehlerhaft: 0,
      fehlt: [],
      bereit: true,
      text: 'Vorschau: Mit geänderter Zuordnung wird hier nicht neu gelesen. Im Programm erscheint die Probe sofort.',
    };
  },

  async import_spalten_bestaetigen(): Promise<ImportErgebnis> {
    const { daten } = await vorschauOffen(true);
    const e = daten['import_ergebnis'] as ImportErgebnis | undefined;
    if (!e) throw fehler('sonstiges', 'Die Beispieldaten für die Spaltenzuordnung fehlen.');
    return e;
  },
};
