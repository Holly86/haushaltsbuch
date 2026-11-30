// Vertrag von P3 (docs/PLAN-SCHRITT-2.md). Gegenstück: app/src-tauri/src/befehle/vertraege.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.

export interface VertraegeBefehle {}
