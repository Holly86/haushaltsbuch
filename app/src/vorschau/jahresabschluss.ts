// Vorschau-Antworten von Schritt 8 · J für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['jahresabschluss'] (je Jahr), ['jahresabschluss_start'] und ['jahresabschluss_ki'] –
// erzeugt in crates/kern/src/vorschau_daten/jahresabschluss.rs. Ändern wird nur nachgespielt.
// `?ki=1` in der Adresse zeigt die Seite mit eingeschalteter KI (Knopf „Mit KI vorschlagen“).

import type {
  JahresabschlussAnsicht,
  JahresabschlussBefehle,
  KiBescheinigungen,
} from "../vertrag/jahresabschluss";
import { fehler, vorschauOffen, type TeilAntworten } from "../vorschau";

async function nurNachspielen(): Promise<null> {
  await vorschauOffen(true);
  return null;
}

export const antworten: TeilAntworten<JahresabschlussBefehle> = {
  async jahresabschluss_ansicht({ jahr }) {
    const { daten, zustand } = await vorschauOffen();
    const alle = daten["jahresabschluss"] as Record<
      string,
      JahresabschlussAnsicht
    >;
    const ansicht =
      alle[String(jahr ?? daten["jahresabschluss_start"])] ??
      alle[String(daten["jahresabschluss_start"])];
    if (!ansicht)
      throw fehler(
        "sonstiges",
        "Die Beispieldaten für den Jahresabschluss fehlen.",
      );
    const kopie = structuredClone(ansicht);
    kopie.nur_lesen = zustand.nur_lesen;
    if (zustand.nur_lesen) kopie.ki_bereit = false;
    else if (new URLSearchParams(window.location.search).get("ki") === "1")
      kopie.ki_bereit = true;
    return kopie;
  },
  jahresabschluss_haken: nurNachspielen,
  async jahresabschluss_bescheinigung_aufnehmen({ eingabe }) {
    await vorschauOffen(true);
    if (eingabe.titel.trim() === "")
      throw fehler(
        "ungueltig",
        "Bitte angeben, welche Bescheinigung erwartet wird.",
      );
    return 0;
  },
  jahresabschluss_bescheinigung_entfernen: nurNachspielen,
  async jahresabschluss_ki_vorschlagen({ jahr }) {
    const { daten } = await vorschauOffen(true);
    // Kurz warten wie ein lokales Modell (der Knopf zeigt solange „Die KI sucht …“).
    await new Promise((fertig) => setTimeout(fertig, 400));
    const ergebnis = structuredClone(
      daten["jahresabschluss_ki"] as KiBescheinigungen,
    );
    if (ergebnis.jahr !== jahr) {
      return {
        jahr,
        vorschlaege: [],
        text: "Vorschau: Vorschläge der KI gibt es nur für das Jahr 2026.",
        ton: "info",
      };
    }
    return ergebnis;
  },
};
