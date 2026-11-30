// Gemeinsamer Baustein „Schreiben entwerfen“ (Schritt 2, AP0). Gegenstück: befehle/schreiben.rs, kern::schreiben.

/** Ein Entwurf aus dem Kern (kern::schreiben::Schreiben). Wird nie verschickt. */
export interface Schreiben {
  titel: string;
  empfaenger: string;
  betreff: string;
  text: string;
  hinweis: string;
  /** Fertiger Brief zum Kopieren oder Speichern. */
  brief: string;
  dateiname: string;
}

export interface SchreibenBefehle {
  /** Speichert den Entwurf als Textdatei (Speichern-Dialog). null = abgebrochen. */
  schreiben_speichern: { args: { dateiname: string; text: string }; antwort: string | null };
}
