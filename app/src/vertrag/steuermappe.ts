// Vertrag von S1 · Steuermappe (docs/PLAN-SCHRITT-3.md). Gegenstück: app/src-tauri/src/befehle/steuermappe.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.

export interface SteuermappeBefehle {}
