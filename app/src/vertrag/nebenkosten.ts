// Vertrag von S5 · Nebenkosten und KI-Aktionen (docs/PLAN-SCHRITT-3.md). Gegenstück: app/src-tauri/src/befehle/nebenkosten.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.

export interface NebenkostenBefehle {}
