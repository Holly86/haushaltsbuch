// Vertrag von T4 · Fremdwährung und Kurse (docs/PLAN-SCHRITT-4.md). Gegenstück: app/src-tauri/src/befehle/kurse.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.

export interface KurseBefehle {}
