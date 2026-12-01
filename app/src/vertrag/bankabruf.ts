// Vertrag von S3 · Bankabruf (FinTS) (docs/PLAN-SCHRITT-3.md). Gegenstück: app/src-tauri/src/befehle/bankabruf.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.

export interface BankabrufBefehle {}
