// Vertrag von AP3 (docs/PLAN-SCHRITT-1.md). Gegenstück: app/src-tauri/src/befehle/buchungen.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.

export interface BuchungenBefehle {}
