// Vertrag von T5 · Notfallfassung (docs/PLAN-SCHRITT-4.md). Gegenstück: app/src-tauri/src/befehle/notfall.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.

export interface NotfallBefehle {}
