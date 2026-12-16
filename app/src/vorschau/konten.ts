// Vorschau-Antworten von Schritt 10 · C (Stand mit der Banking-App abgleichen) für den Browser.
// Daten: vorschauDaten()['konten_abgleich'] und ['konten_abgleich_spiel'] – erzeugt in
// crates/kern/src/vorschau_daten/konten.rs. Mit `&szenario=abgleich` kommt eine Kopie des
// Beispielhaushalts, in der zwei Konten nur Exporte kennen (kein Kontoauszug, Anfangsstand 0,00 €).
//
// Die Vorschau rechnet nicht. Der Kern hat je Konto Fälle vorbereitet: Der Stand, der passt
// (`passt_stand`), und – wo es ihn gibt – ein Stand, der abweicht. Jede andere Eingabe zeigt den
// vorbereiteten abweichenden Fall. Start, Konten und „Zu erledigen“ wechseln mit.

import type { KontenAnsicht, StartAnsicht } from '../vertrag';
import type { ZuErledigenAnsicht } from '../vertrag/aufgaben';
import type { AbgleichAnsicht, AbgleichErgebnis, KontenBefehle } from '../vertrag/konten';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';
import { antworten as aufgaben, aufgabenErsetzen } from './aufgaben';

interface Danach {
  ergebnis: AbgleichErgebnis;
  start: StartAnsicht;
  konten: KontenAnsicht;
  zu_erledigen: ZuErledigenAnsicht;
  /** Nach „Später prüfen“: der gespeicherte Abgleich wird wieder entfernt. */
  entfernt?: Danach;
}

interface Spiel {
  /** Dieser Stand passt, z. B. „1.046,15“. */
  passt_stand: string;
  passt: Danach;
  /** Geprüft, nichts gespeichert (fehlt, wenn jeder Stand passt). */
  abweichung?: AbgleichErgebnis;
  spaeter?: Danach;
  anpassen?: Danach;
  /** Je vorhandenem Abgleich: so sieht es nach dem Entfernen aus. */
  loeschen: Record<string, Danach>;
}

let ansicht: AbgleichAnsicht | null = null;
/** Der zuletzt mit „Später prüfen“ gespeicherte Fall je Abgleich (für „Anpassen“ und „Entfernen“ danach). */
const gespeichert = new Map<number, { konto: number; fall: Danach }>();

async function stand(aendern = false) {
  const { daten, zustand } = await vorschauOffen(aendern);
  ansicht ??= structuredClone(daten['konten_abgleich'] as AbgleichAnsicht);
  const spiele = (daten['konten_abgleich_spiel'] ?? {}) as Record<string, Spiel>;
  return { daten, spiele, nurLesen: zustand.nur_lesen };
}

/** Nur die Ziffern und das Vorzeichen: „1.046,15 €“ und „1046,15“ sind dieselbe Eingabe. */
function normal(text: string): string {
  const t = text.replace(/[€\s.]/g, '').replace('−', '-');
  return t.includes(',') ? t.replace(/0+$/, '').replace(/,$/, '') : t;
}

/** Zeigt den vorbereiteten Zustand in allen Ansichten (Start, Konten, „Zu erledigen“, Abgleich). */
async function uebernehmen(fall: Danach, hinweis: string): Promise<AbgleichErgebnis> {
  const { daten, nurLesen } = await stand(true);
  daten.start = fall.start;
  daten.konten = fall.konten;
  await aufgabenErsetzen(fall.zu_erledigen);
  ansicht = { ...structuredClone(fall.ergebnis.ansicht), nur_lesen: nurLesen };
  return { ...fall.ergebnis, text: `${hinweis}${fall.ergebnis.text}`, ansicht };
}

export const antworten: TeilAntworten<KontenBefehle> = {
  async konten_abgleich_ansicht() {
    const { nurLesen } = await stand();
    return { ...(ansicht as AbgleichAnsicht), nur_lesen: nurLesen };
  },

  async konto_abgleichen({ konto, eingabe, entscheidung }) {
    const { spiele } = await stand(true);
    // Die Prüfungen des Kerns in Kürze; gerechnet wird hier nichts.
    if (!/^\d{1,2}\.\d{1,2}\.\d{4}$/.test(eingabe.datum.trim())) {
      throw fehler('ungueltig', 'Bitte den Tag angeben, an dem der Stand galt, z. B. 30.11.2026.');
    }
    if (eingabe.stand.trim() === '') {
      throw fehler('ungueltig', 'Bitte den Stand laut Banking-App eintragen, z. B. 1.250,00.');
    }
    if (!/^[-−+]?\d{1,3}(\.?\d{3})*(,\d{1,2})?\s*€?$/.test(eingabe.stand.trim())) {
      throw fehler(
        'ungueltig',
        `Stand laut Banking-App: „${eingabe.stand}“ ist kein gültiger Betrag. Erwartet wird zum Beispiel 1.234,56`,
      );
    }
    const spiel = spiele[String(konto)];
    if (!spiel) {
      throw fehler('ungueltig', 'Vorschau: Für dieses Konto ist kein Abgleich vorbereitet.');
    }
    const passt = normal(eingabe.stand) === normal(spiel.passt_stand);
    if (passt || !spiel.abweichung) {
      return uebernehmen(
        spiel.passt,
        passt ? '' : `Vorschau: Statt Ihrer Eingabe wurde der Beispielstand ${spiel.passt_stand} € eingetragen. `,
      );
    }
    if (entscheidung === null) return structuredClone(spiel.abweichung);
    const fall = entscheidung === 'anpassen' ? spiel.anpassen : spiel.spaeter;
    if (!fall) {
      throw fehler(
        'ungueltig',
        'Kontoauszüge belegen den Anfangsstand dieses Kontos – er lässt sich nicht aus der Banking-App anpassen.',
      );
    }
    const ergebnis = await uebernehmen(fall, '');
    if (entscheidung === 'spaeter') {
      const id = ergebnis.ansicht.konten.find((k) => k.konto_id === konto)?.abweichungen[0]?.abgleich_id;
      if (id != null) gespeichert.set(id, { konto, fall });
    }
    return ergebnis;
  },

  async konto_abgleich_anpassen({ id }) {
    const { spiele } = await stand(true);
    const merk = gespeichert.get(id);
    const fall = merk ? spiele[String(merk.konto)]?.anpassen : undefined;
    if (!fall) {
      throw fehler(
        'ungueltig',
        'Kontoauszüge belegen den Anfangsstand dieses Kontos – er lässt sich nicht aus der Banking-App anpassen.',
      );
    }
    gespeichert.delete(id);
    return uebernehmen(fall, '');
  },

  async konto_abgleich_loeschen({ id }) {
    const { spiele } = await stand(true);
    const merk = gespeichert.get(id);
    if (merk?.fall.entfernt) {
      gespeichert.delete(id);
      return uebernehmen(merk.fall.entfernt, '');
    }
    const fall = Object.values(spiele)
      .map((s) => s.loeschen[String(id)])
      .find((f) => f !== undefined);
    const vorhanden = (ansicht as AbgleichAnsicht).konten.some((k) => k.eintraege.some((e) => e.id === id));
    if (!fall || !vorhanden) throw fehler('ungueltig', 'Diesen Abgleich gibt es nicht mehr.');
    return uebernehmen(fall, '');
  },

  async konto_anlegen_mit_stand({ konto, stand: standHeute }) {
    // Wie im Kern: erst die übrigen Felder (Name), dann der Stand.
    if (konto.name.trim() === '') throw fehler('ungueltig', 'Das Konto braucht einen Namen.');
    if (standHeute.trim() === '') {
      throw fehler('ungueltig', 'Bitte den Stand von heute laut Bank eintragen, z. B. 1.250,00.');
    }
    if (!/^[-−+]?\d{1,3}(\.?\d{3})*(,\d{1,2})?\s*€?$/.test(standHeute.trim())) {
      throw fehler(
        'ungueltig',
        `Stand heute laut Bank: „${standHeute}“ ist kein gültiger Betrag. Erwartet wird zum Beispiel 1.234,56`,
      );
    }
    const { heute } = (await stand(true), ansicht as AbgleichAnsicht);
    const ergebnis = await aufgaben.konto_speichern({
      id: null,
      konto: { ...konto, anfangsdatum: heute, anfangssaldo: standHeute.trim().replace(/\s*€$/, '') },
      bestaetigt: true,
    });
    return {
      ...ergebnis,
      text: `${ergebnis.text} Stand heute laut Bank: ${standHeute.trim().replace(/\s*€$/, '')} € – belegt bis ${heute}.`,
    };
  },
};
