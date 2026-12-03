// Vorschau-Antworten von R3 · Vorschläge aus Buchungen (ohne Programmkern).
// Daten: crates/kern/src/vorschau_daten/vorschlaege.rs. Angelegt wird in der Vorschau nichts;
// „angenommen“ nimmt den Vorschlag nur aus der Liste „Zu erledigen“ (wie eine Antwort).
// Schritt 7 · V: Mit `&szenario=vorschlaege` kommen viele Vorschläge und eine (nachgespielte) KI
// dazu; „Mit KI einordnen“ spielt den vom Kern aufgezeichneten Lauf ab und zeigt danach dessen
// Ergebnis. Die Vorschau rechnet und sortiert nichts selbst.

import type {
  Folgefrage,
  VorschlaegeAnsicht,
  VorschlaegeBefehle,
  Vorlage,
} from '../vertrag/vorschlaege';
import type { KiArbeitAnzeige, KiArbeitEnde } from '../vertrag/ki';
import { antworten as aufgabenAntworten } from './aufgaben';
import { laufAbspielen } from './ki';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

interface KiLauf {
  staende: KiArbeitAnzeige[];
  ende: KiArbeitEnde;
  ansicht: VorschlaegeAnsicht;
  vorlagen: Record<string, Vorlage>;
}

async function daten() {
  const { daten: alle } = await vorschauOffen();
  return {
    ansichten: alle['vorschlaege_ansichten'] as Record<string, VorschlaegeAnsicht>,
    vorlagen: alle['vorschlaege_vorlagen'] as Record<string, Vorlage>,
    folgefragen: alle['vorschlaege_folgefragen'] as Record<string, Folgefrage>,
    lauf: (alle['vorschlaege_ki_lauf'] as KiLauf | undefined) ?? null,
  };
}

/** Aufgaben, die in dieser Sitzung schon beantwortet oder angenommen sind. */
const erledigt = new Set<number>();
/** Der aufgezeichnete Lauf „Vorschläge einordnen“ ist abgespielt. */
let eingeordnet = false;

const NUR_VORSCHAU = 'Es wurde nichts gespeichert.';

export const antworten: TeilAntworten<VorschlaegeBefehle> = {
  async vorschlaege_ansicht({ art }) {
    const d = await daten();
    const quelle = art === 'vertrag' && eingeordnet && d.lauf ? d.lauf.ansicht : d.ansichten[art];
    const ansicht = structuredClone(quelle);
    if (!ansicht) throw fehler('ungueltig', 'Die Vorschau kennt diese Vorschläge nicht.');
    const offen = new Set((await aufgabenAntworten.zu_erledigen_ansicht(undefined)).aufgaben.map((a) => a.id));
    const sichtbar = (id: number) => offen.has(id) && !erledigt.has(id);
    ansicht.aufgaben = ansicht.aufgaben.filter((a) => sichtbar(a.id));
    ansicht.gruppen = ansicht.gruppen
      .map((g) => ({ ...g, eintraege: g.eintraege.filter((e) => sichtbar(e.aufgabe_id)) }))
      .filter((g) => g.eintraege.length > 0);
    return ansicht;
  },

  async vorschlag_vorlage({ aufgabeId, art }) {
    const d = await daten();
    const vorlagen = eingeordnet && d.lauf ? d.lauf.vorlagen : d.vorlagen;
    const vorlage = vorlagen[`${aufgabeId}:${art}`];
    if (!vorlage || erledigt.has(aufgabeId)) throw fehler('ungueltig', 'Dieser Vorschlag ist schon erledigt.');
    return structuredClone(vorlage);
  },

  async vorschlag_angenommen({ aufgabeId }) {
    await vorschauOffen(true);
    erledigt.add(aufgabeId);
    try {
      const offen = await aufgabenAntworten.zu_erledigen_ansicht(undefined);
      const aufgabe = offen.aufgaben.find((a) => a.id === aufgabeId);
      const antwort = aufgabe?.antworten.find((a) => a.kennung.startsWith('formular:'));
      if (aufgabe && antwort) await aufgabenAntworten.aufgabe_beantworten({ id: aufgabeId, antwort: antwort.kennung });
    } catch {
      // schon aus der Liste
    }
    return 'Vorschau: Hier würde jetzt angelegt. Es wurde nichts gespeichert.';
  },

  async vorschlag_umbuchung_planen({ eingabe }) {
    await vorschauOffen(true);
    if (!eingabe.name.trim()) throw fehler('ungueltig', 'Bitte einen Namen eingeben.');
    if (eingabe.an_konto_id === eingabe.von_konto_id) {
      throw fehler('ungueltig', 'Eine Umbuchung verbindet zwei verschiedene Konten.');
    }
    erledigt.add(eingabe.aufgabe_id);
    try {
      await aufgabenAntworten.aufgabe_beantworten({ id: eingabe.aufgabe_id, antwort: 'formular:umbuchung' });
    } catch {
      // schon aus der Liste
    }
    return { planposten_id: 0, satz: 'Vorschau: Hier würde die regelmäßige Umbuchung jetzt geplant. Es wurde nichts gespeichert.' };
  },

  async vorschlag_zur_buchung({ umsatzId }) {
    const f = (await daten()).folgefragen[String(umsatzId)];
    return f && !erledigt.has(f.aufgabe_id) ? structuredClone(f) : null;
  },

  // ── Schritt 7 · V ──

  async vorschlaege_anlegen({ aufgaben }) {
    await vorschauOffen(true);
    if (aufgaben.length === 0) throw fehler('ungueltig', 'Bitte mindestens einen Vorschlag wählen.');
    // Nur aus dieser Liste nehmen (nicht aus „Zu erledigen“), damit „Rückgängig“ sie zurückbringt.
    for (const id of aufgaben) erledigt.add(id);
    return {
      satz: `Vorschau: Hier würden die gewählten Vorschläge jetzt einzeln angelegt – vorausgefüllt, ohne Dialog. ${NUR_VORSCHAU}`,
      angelegt: aufgaben.map((id) => ({ aufgabe_id: id, art: 'vertrag', id: 0, name: '' })),
      fehler: [],
    };
  },

  async vorschlaege_anlegen_rueckgaengig({ angelegt }) {
    await vorschauOffen(true);
    for (const a of angelegt) erledigt.delete(a.aufgabe_id);
    return 'Vorschau: zurückgenommen – die Vorschläge stehen wieder in der Liste.';
  },

  async vorschlag_zeigen({ herkunft }) {
    await vorschauOffen(true);
    const d = await daten();
    const ansicht = eingeordnet && d.lauf ? d.lauf.ansicht : d.ansichten['vertrag'];
    const eintrag = ansicht?.ausgeblendet.find((a) => a.herkunft === herkunft);
    if (!eintrag) throw fehler('ungueltig', 'Dieser Vorschlag ist nicht mehr ausgeblendet.');
    return `Vorschau: Im Programm stünde „${eintrag.titel}“ jetzt wieder in der Liste. ${NUR_VORSCHAU}`;
  },

  async vorschlaege_ki_einordnen() {
    await vorschauOffen(true);
    const d = await daten();
    const ansicht = d.ansichten['vertrag'];
    if (!d.lauf || !ansicht?.ki.bereit) {
      throw fehler('ungueltig', 'Vorschau: Die KI ist hier aus. Mit „&szenario=vorschlaege“ zeigt die Vorschau einen nachgespielten Lauf.');
    }
    const lauf = d.lauf;
    return laufAbspielen(lauf.staende, lauf.ende, () => {
      eingeordnet = true;
    });
  },
};
