// Vertrag von P5 (docs/PLAN-SCHRITT-2.md). Gegenstück: app/src-tauri/src/befehle/ki.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.

import type { Kennzahl } from '../vertrag';
import type { SzenarioEingabe, SzenarioErgebnis } from './plan';

export interface KiAnbindung {
  aktiv: boolean;
  /** Eingeschaltet, mit Schlüssel und Modell. */
  bereit: boolean;
  /** „aus“, „bereit“, „Schlüssel fehlt“ … */
  zustand: string;
  ton: 'gut' | 'achtung' | 'neutral';
  adresse: string;
  modell: string;
  /** Nur ob ein Schlüssel eingetragen ist. Der Wert selbst kommt nie in die Oberfläche. */
  schluessel_eingetragen: boolean;
  zeitlimit_sekunden: string;
  /** Monatsbudget in Cent als ganze Zahl (für das Eingabefeld). */
  budget_cent: string;
  budget_text: string;
  /** Cent je 1 Million Token. */
  preis_eingabe: string;
  preis_ausgabe: string;
  /** Schritt 7: Dienst auf diesem PC oder im eigenen Netz (http://). */
  lokal: boolean;
  /** Schritt 7: beide Preise 0 – keine Kostenangaben, kein Budget. */
  kostenlos: boolean;
  /** „Lokales Modell (auf diesem PC oder im eigenen Netz)“ oder „Anbieter im Internet“. */
  art_text: string;
}

export interface KiAuswahl {
  kennung: string;
  titel: string;
  text: string;
  gewaehlt: boolean;
}

export interface KiAktion {
  kennung: string;
  titel: string;
  modus: 'automatisch' | 'fragen' | 'aus';
  /** Schwelle in Prozent (zählt bei „automatisch“). */
  prozent: number;
  /** Fertiger Text, z. B. „automatisch ab 90 %“. */
  einstellung: string;
  abweichend: boolean;
  /** Nutzt das Programm diese Schwelle schon? */
  angeschlossen: boolean;
  automatisch: number;
  gefragt: number;
  korrigiert: number;
  auffaellig: boolean;
}

export interface KiErsetzt {
  platzhalter: string;
  anzahl: number;
}

export interface KiProbe {
  original: string;
  /** „So würde gesendet“. */
  gesendet: string;
  ersetzt: KiErsetzt[];
  sicher: boolean;
  text: string;
}

export interface KiSchwaerzen {
  gruppen: { titel: string; anzahl: number }[];
  anschrift: string;
  begriffe: string;
  fallbacks: KiAuswahl[];
  beispieltext: string;
  probe: KiProbe;
}

export interface KiProtokollZeile {
  id: number;
  tag: string;
  aktion: string;
  groesse: string;
  kosten: string;
  ergebnis: string;
  ton: 'gut' | 'achtung' | 'info' | 'neutral';
  status: string;
  /** Schritt 10 · I: Name und Version des Prompts („erklaeren v2“); leer bei älteren Zeilen. */
  prompt: string;
}

export interface KiAnsicht {
  nur_lesen: boolean;
  anbindung: KiAnbindung;
  /** „KI-Kosten November“ mit Rechenweg; Untertitel „von 8,00 € Monatsbudget“. */
  kosten: Kennzahl;
  budget_erreicht: boolean;
  hinweis: string;
  voreinstellungen: KiAuswahl[];
  aktionen: KiAktion[];
  statistik_hinweis: string;
  schwaerzen: KiSchwaerzen;
  protokoll: KiProtokollZeile[];
  protokoll_hinweis: string;
  ohne_kategorie: number;
  ohne_kategorie_text: string;
  texterkennung: { verfuegbar: boolean; text: string };
  /** S5: Was die KI an Offenem vorbereiten könnte (Rückfragen zu Belegen, Zahlungen, Nebenkosten). */
  vorbereiten: { anzahl: number; text: string; moeglich: boolean };
  /** T3: Automatische Schritte mit „Zurücknehmen“. */
  schritte: KiSchritte;
  /** T3: Vorbelegung für „Zeitraum kategorisieren“ (alle Buchungen, mit Vorschlägen). */
  zeitraum: KiSchaetzung;
  /** Schritt 7: offene Rückfragen der KI. */
  rueckfragen: number;
  rueckfragen_text: string;
  /** Schritt 7: von der KI angelegte Kategorien (zurücknehmbar). */
  neue_kategorien: KiNeueKategorie[];
  /** Schritt 8 · E: Was nach dem Einlesen geschieht und der letzte Lauf. */
  nach_einlesen: KiNachEinlesen;
  /** Schritt 10 · I: Analyse im Hintergrund („Aufgefallen“ auf dem Start). */
  analyse: { aktiv: boolean; bei_kosten: boolean; kostenlos: boolean; kurz: string };
  /** Schritt 10 · C: Welche Einstellung „Gegenparteien je Auftrag“ gerade gilt (lokales Modell: eigene). */
  stapel_einstellung: 'ki.stapel_gruppen' | 'ki.stapel_gruppen_lokal';
}

// ── Schritt 8 · E: Die KI arbeitet nach dem Einlesen selbstständig ─────────────

/** Sprung aus der Meldung am Ende: Geld › Buchungen, Monat und Herkunft „von der KI“. */
export interface KiSprung {
  /** „12 Zuordnungen der KI ansehen“ (ohne Pfeil) */
  text: string;
  seite: string;
  reiter: string;
  /** Monat der Buchungsliste („2026-11“). */
  monat: string;
  /** Herkunftsfilter der Buchungsliste („ki“). */
  herkunft: string;
}

export interface KiNachEinlesen {
  /** Möglichkeiten der Einstellung `ki.nach_einlesen` (standard, automatisch, fragen, aus). */
  wahl: { kennung: string; titel: string; text: string; gewaehlt: boolean }[];
  /** Was gerade gilt (bei „Passend zum Anbieter“ aufgelöst). */
  modus: 'automatisch' | 'fragen' | 'aus';
  /** Kurz für die Kopfzeile, z. B. „automatisch (kostenloses Modell)“. */
  status: string;
  /** Was nach dem nächsten Einlesen geschieht. */
  text: string;
  /** Dasselbe kurz (zugeklappte Zeile). */
  kurz: string;
  /** Vorgemerkte Buchungen, die auf die Antwort in „Zu erledigen“ warten. */
  wartend: number;
  letzter: { tag: string; text: string; ton: 'gut' | 'info' | 'achtung'; sprung: KiSprung | null } | null;
}

export interface KiNeueKategorie {
  id: number;
  pfad: string;
  /** „3 Buchungen“ */
  umfang: string;
}

// ── Schritt 7 · K: Arbeit im Hintergrund, Rückfragen ─────────────────────────

/** Stand einer laufenden Arbeit – alle Texte fertig aus dem Kern. */
export interface KiArbeitAnzeige {
  titel: string;
  schritt: string;
  /** „Das Modell antwortet seit 34 s“ oder leer. */
  wartezeit: string;
  /** Breite des Balkens (0–100); null = unbekannt. */
  prozent: number | null;
  /** „2 von 9“ oder leer. */
  zaehler: string;
  wartet_auf_ki: boolean;
  abbrechen_angefragt: boolean;
}

export interface KiArbeitEnde {
  titel: string;
  text: string;
  ton: 'gut' | 'info' | 'achtung';
  /** Offene Rückfragen der KI – dann öffnet sich der Dialog. */
  rueckfragen: number;
}

/** Ereignis `ki-arbeit` aus dem Programmfenster (in der Vorschau: `hhb-ki-arbeit`). */
export interface KiArbeitMeldung {
  laeuft: boolean;
  anzeige: KiArbeitAnzeige | null;
  ende: KiArbeitEnde | null;
  /** Schritt 8 · E: Sprung aus der Meldung am Ende (z. B. „12 Zuordnungen der KI ansehen →“). */
  sprung?: KiSprung | null;
}

export interface KiRueckfrage {
  id: number;
  gegenpartei: string;
  beispiel: string;
  /** „4 Buchungen · Ausgabe · zuletzt am 28.11.2026“ */
  umfang: string;
  frage: string;
  /** Antworten der KI (kennung = Kategorie-Id). */
  antworten: KiAuswahl[];
  /** Alle passenden Kategorien für „Andere Kategorie …“. */
  andere: KiAuswahl[];
  /** „Künftig immer so für „…“ (Regel)“ */
  regel_text: string;
}

export interface KiRueckfragen {
  titel: string;
  text: string;
  fragen: KiRueckfrage[];
}

// ── T3 · KI erklärt, Rückgängig ─────────────────────────────────────────────

/** Was sich an einem automatischen Schritt korrigieren lässt (Seitenpanel). */
export interface KiKorrekturFelder {
  /** Dokumentarten zur Auswahl; leer = Art nicht korrigierbar. */
  arten: KiAuswahl[];
  /** Betrag als Text („899,00“); null = nicht korrigierbar. */
  betrag: string | null;
  /** „12.11.2026“; null = nicht korrigierbar. */
  datum: string | null;
  /** Betriebe zur Auswahl (kennung = Id); leer = nicht korrigierbar. */
  betriebe: KiAuswahl[];
  /** Was nach dem Speichern neu läuft. */
  hinweis: string;
}

export interface KiSchrittZeile {
  /** Kennung des Schritts für „Zurücknehmen“ und „Korrigieren“. */
  schluessel: string;
  tag: string;
  wer: 'KI' | 'Regel' | 'Automatik';
  was: string;
  /** „automatisch · 96 %“, „Vorschlag · 72 %“, „Regel „…““, „zurückgenommen“ … */
  zustand: string;
  ton: 'gut' | 'info' | 'achtung' | 'neutral';
  /** Beschriftung des Knopfs; leer = keiner. */
  knopf: string;
  /** Warum es keinen Knopf gibt. */
  grund: string;
  korrektur: KiKorrekturFelder | null;
}

export interface KiSchritte {
  zeilen: KiSchrittZeile[];
  hinweis: string;
  /** Einstellung `ki.schritte_tage` als Text („90“). */
  tage: string;
  /** Wie viele Schritte sich noch zurücknehmen oder ablehnen lassen. */
  offen: number;
}

/** Kostenschätzung für „Zeitraum kategorisieren“ – bevor etwas gesendet wird. */
export interface KiSchaetzung {
  ohne: number;
  vorschlaege: number;
  /** Davon erkennt das eingebaute Händlerwissen (ohne KI). */
  haendler: number;
  /** So viele Gegenparteien gehen an die KI. */
  gegenparteien: number;
  auftraege: number;
  /** Schritt 8 · E: So viele Buchungen gehen an die KI. */
  an_ki: number;
  /** „höchstens 0,42 ct“ */
  kosten: string;
  text: string;
  moeglich: boolean;
}

/** Ergebnis eines Kategorisier-Laufs (fertige Sätze aus dem Kern). */
export interface KiKategorisiert {
  gefunden: number;
  haendler: number;
  gesendet: number;
  automatisch: number;
  vorgeschlagen: number;
  rueckfragen_buchungen: number;
  rueckfragen: number;
  neue_kategorien: string[];
  ohne_antwort: number;
  /** Teile von „angesehen“ – zusammen mit automatisch, Vorschlag, ohne Antwort ergeben sie `gesendet`. */
  mit_rueckfrage: number;
  inzwischen_geaendert: number;
  vorschlag_bleibt: number;
  unveraendert: number;
  offen: number;
  auftraege: number;
  abgebrochen: boolean;
  text: string;
  ton: 'gut' | 'info' | 'achtung';
}

/** Was „Erklären“ vom Rechenweg schickt – nur fertige Texte aus dem Kern. */
export interface KiErklaerEingabe {
  titel: string;
  zeilen: { text: string; betrag: string }[];
  ergebnis_titel: string;
  ergebnis: string;
}

export interface KiErklaerung {
  text: string;
  /** Die Gegenprüfung hat bestanden: jede Zahl steht im Rechenweg. */
  verlaesslich: boolean;
  ton: 'gut' | 'info' | 'achtung';
  hinweis: string;
}

export interface KiSzenarioVorschlag {
  moeglich: boolean;
  text: string;
  ton: 'gut' | 'info' | 'achtung';
  eingabe: SzenarioEingabe | null;
  /** Vom Programm gerechnet (dieselbe Rechnung wie Plan › Was wäre wenn). */
  ergebnis: SzenarioErgebnis | null;
  verworfen: string[];
}

export interface KiKorrekturEingabe {
  schluessel: string;
  art?: string | null;
  betrag?: string | null;
  datum?: string | null;
  betrieb_id?: number | null;
}

/** S5: Ergebnis von „Offenes mit der KI vorbereiten“. */
export interface KiVorbereitet {
  saetze: string[];
  text: string;
  ton: 'gut' | 'info' | 'achtung';
}

export interface KiMeldung {
  text: string;
  ton: 'gut' | 'info' | 'achtung';
}

export interface KiBefehle {
  ki_ansicht: { args: undefined; antwort: KiAnsicht };
  /** Einstellung `ki.…` setzen. Für `ki.schluessel` entfernt ein leerer Wert den Schlüssel. */
  ki_einstellung_setzen: { args: { schluessel: string; wert: string }; antwort: KiAnsicht };
  ki_voreinstellung_waehlen: { args: { kennung: string }; antwort: KiAnsicht };
  ki_schwelle_setzen: {
    args: { aktion: string; modus: 'automatisch' | 'fragen' | 'aus'; prozent: number };
    antwort: KiAnsicht;
  };
  ki_verbindung_testen: {
    args: undefined;
    antwort: { ergebnis: { in_ordnung: boolean; text: string }; ansicht: KiAnsicht };
  };
  /** `von`/`bis` als JJJJ-MM-TT oder null (alle Buchungen ohne Kategorie). */
  ki_kategorien_vorschlagen: {
    args: { von: string | null; bis: string | null };
    antwort: { ergebnis: KiMeldung; ansicht: KiAnsicht };
  };
  ki_schwaerzen_probe: { args: { text: string }; antwort: KiProbe };
  /** S5: Rückfragen zu Belegen, wartende Zahlungen und unbekannte Nebenkosten-Posten an die KI geben. */
  ki_offenes_vorbereiten: { args: undefined; antwort: { ergebnis: KiVorbereitet; ansicht: KiAnsicht } };
  // T3
  /** Ist „Erklären“ am Rechenweg möglich (KI an und bereit)? */
  ki_erklaeren_bereit: { args: undefined; antwort: boolean };
  ki_erklaeren: { args: { eingabe: KiErklaerEingabe }; antwort: KiErklaerung };
  ki_szenario_vorschlagen: { args: { frage: string }; antwort: KiSzenarioVorschlag };
  /** Speichert den Vorschlag als Szenario; Antwort: dessen Nummer. */
  ki_szenario_uebernehmen: { args: { eingabe: SzenarioEingabe }; antwort: number };
  ki_zuruecknehmen: { args: { schluessel: string }; antwort: { ergebnis: KiMeldung; ansicht: KiAnsicht } };
  ki_korrigieren: { args: { eingabe: KiKorrekturEingabe }; antwort: { ergebnis: KiMeldung; ansicht: KiAnsicht } };
  /** `von`/`bis` als JJJJ-MM-TT oder null. */
  ki_zeitraum_schaetzen: {
    args: { von: string | null; bis: string | null; mitVorschlaegen: boolean };
    antwort: KiSchaetzung;
  };
  /** Schritt 7: startet „Kategorien vergeben“ im Hintergrund; Fortschritt und Ergebnis als Ereignis. */
  ki_zeitraum_kategorisieren: {
    args: { von: string | null; bis: string | null; mitVorschlaegen: boolean };
    antwort: KiArbeitAnzeige;
  };
  ki_arbeit_stand: { args: undefined; antwort: KiArbeitAnzeige | null };
  /** Nach dem laufenden Schritt aufhören; false, wenn nichts läuft. */
  ki_arbeit_abbrechen: { args: undefined; antwort: boolean };
  ki_rueckfragen: { args: undefined; antwort: KiRueckfragen };
  ki_rueckfrage_beantworten: {
    args: { id: number; kategorieId: number; regel: boolean };
    antwort: { text: string; ansicht: KiRueckfragen };
  };
  ki_rueckfrage_verwerfen: { args: { id: number }; antwort: { text: string; ansicht: KiRueckfragen } };
  ki_neue_kategorie_zuruecknehmen: { args: { id: number }; antwort: { ergebnis: KiMeldung; ansicht: KiAnsicht } };
}
