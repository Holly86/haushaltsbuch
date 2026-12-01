// Vertrag von S2 · Betriebe, EÜR und Übergabe an WISO (docs/PLAN-SCHRITT-3.md). Gegenstück: app/src-tauri/src/befehle/betrieb.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.

export interface BetriebBefehle {}
