// Vertrag von S4 · Paperless-ngx und PSD2 (docs/PLAN-SCHRITT-3.md). Gegenstück: app/src-tauri/src/befehle/paperless.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.

export interface PaperlessBefehle {}
