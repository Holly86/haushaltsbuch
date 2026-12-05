# Schritt 6 · Rückmeldungen aus dem ersten Praxistest

Stand 03.12.2026. Grundlage: Rückmeldungen aus dem ersten Praxistest auf einem Windows-PC (Konto angelegt, ein Kontoauszug eingelesen, Kategorien zugeordnet) und das zweite UI/UX-Review. Keine Daten aus diesen Rückmeldungen in Code, Tests oder Texte übernehmen – nur Beispielhaushalt „Tom und Lena“.

## Entschieden

- **Keine Datenbank (MariaDB).** Die verschlüsselte Haushaltsdatei bleibt; neu ist, dass der Mensch ihren **Speicherort selbst wählt** (und Sicherungen wie bisher als Datei).
- **Rückmeldung nach jeder Aktion**, die etwas speichert: Dialog schließt, kurze Meldung unten rechts (`melden()` aus `teile/Meldungen.tsx`). Fehler bleiben im Dialog stehen.
- **Jede Aktion führt zu einer kurzen nächsten Frage**, wo es einen sinnvollen nächsten Schritt gibt (z. B. nach dem Zuordnen einer Kategorie: „Steckt ein Vertrag dahinter?“). Ohne KI aus Regeln, mit KI genauer. Die KI rechnet keine Beträge.
- **WISO:** Eine offene Import-Schnittstelle für Fremddaten gibt es nicht. Der Weg bleibt: Tabellen und Ausfüllhinweise, dazu neu die Belege als Dateien, die man in die WISO-Steuer-Box hochlädt. Das Programm lädt nichts selbst hoch.

## Schon da (Grundlagen, gemeinsam)

| Baustein | Datei | Benutzen |
|---|---|---|
| Popup schließt nur bei Druck **und** Loslassen auf dem Hintergrund | `teile/Dialog.tsx` | nichts tun |
| Datumsfeld mit Kalender | `teile/DatumFeld.tsx` (`wert`, `onWert`, sonst wie `<input>`) | ersetzt jedes Textfeld für ein Datum (`placeholder="TT.MM.JJJJ"`) |
| Meldungen | `teile/Meldungen.tsx` → `melden(text, art?, aktion?)` | nach jedem erfolgreichen Speichern; Text als ganzer Satz mit Punkt („Konto „Girokonto“ angelegt.“); Aktion z. B. `{ text: 'Ansehen →', tun }` |

## Pakete

| Paket | Inhalt |
|---|---|
| **R1 Dialoge und Formulare** | Alle 47 Datumsfelder auf `DatumFeld`. Jeder Dialog, der speichert: nach Erfolg schließen + `melden()`; nie in einen anderen Dialog „weiterspringen“ (heute: nach „Konto anlegen“ öffnet sich „Konto ändern“). Konto-Dialog: Abschnitt Bankzugang (FinTS) nur bei Zugang FinTS, PSD2 nur bei PSD2, weitere Abschnitte (Bankzugang, Verwalten) als `Abschnitt`. Buchungsdialog: Kategorie ändern schließt nach Bestätigen mit Meldung (mit „Rückgängig“, wenn der Kern das kann); „Ändern →“ ohne Pfeil, wenn es kein Sprung ist; kein doppelter Knopf „Kategorie ändern“. Alle Dialoge durchgehen (Liste im Bericht). |
| **R2 Speicherort und „vorläufig“** | Speicherort wählen: beim ersten Start (vorgeschlagen `Dokumente\Haushaltsbuch`; liegt „Dokumente“ in OneDrive, Hinweis und Vorschlag `C:\Users\<Name>\Haushaltsbuch`), später unter System › Daten und Sicherung „Speicherort ändern …“ (Datei sicher umziehen: schließen, kopieren, Kopie öffnen und prüfen, alte Datei erst nach Rückfrage entfernen oder als Sicherung behalten) und „Andere Haushaltsdatei öffnen …“; auch auf der Entsperren-Seite. Der gewählte Ort steht in einer kleinen Einstellungsdatei des Programms (`app_config_dir`), nicht in der Haushaltsdatei. „vorläufig“ verständlich: an jeder Stelle ein Satz aus dem Kern, *warum* (z. B. „Kontoauszüge belegen den Stand bis 30.10.2026; für die Zeit danach fehlt ein Nachweis.“) und was hilft; die Pille „1 Konto vorläufig“ in der Kopfleiste öffnet eine kurze Liste mit Sprung. Anfangsstand aus dem ersten Kontoauszug vorschlagen (Aufgabe mit „Übernehmen“), wenn der Auszug vor dem Anfangsdatum beginnt oder der Anfangssaldo 0 ist und nichts davor gebucht ist. |
| **R3 Vorschläge aus Buchungen** | Kern erkennt aus eingelesenen und zugeordneten Buchungen: **Vertrag** (wiederkehrend gleiche Gegenpartei/Gläubiger-ID/Mandat, Kategorien wie Versicherung, Kredit, Miete/Hausverwaltung, Strom, Telefon, Abo), **Planposten** (regelmäßige Ein- und Ausgaben ohne Posten im Monatsblatt), **Besitz** (Kauf mit Garantie-Bedeutung: Elektronik, Haushaltsgeräte, Möbel ab einstellbarem Betrag). Je Fund eine Aufgabe in „Zu erledigen“ mit „Anlegen …“ (öffnet das bekannte Formular **vorausgefüllt**: Anbieter, Betrag, Rhythmus, nächste Fälligkeit, Konto, Kategorie; der Mensch ergänzt), „Kein Vertrag“ / „Nicht aufnehmen“ (kommt nicht wieder). Auslöser: nach jedem Einlesen und nach jedem Zuordnen einer Kategorie (dann direkt im Buchungsdialog als kurze Folgefrage). KI (wenn eingeschaltet, Schwellen aus KI und Automatik) ergänzt Art und Anbieter-Namen und formuliert die Frage; ohne KI gilt die Regel. Einstellungen für Schwellen (Mindestanzahl Wiederholungen, Mindestbetrag Besitz). Tests mit Beispielhaushalt. Leere Seite „Alle Verträge“: zeigt gefundene Vorschläge statt nur „Noch keine Verträge“. |
| **R4 WISO und Feinschliff** | WISO-Übergabe: ZIP enthält zusätzlich je Posten den Beleg als Datei (Ordner „Für die WISO-Steuer-Box“) und eine Anleitung mit den Wegen in WISO Steuer; Seite erklärt in einem Satz, wie es weitergeht; Fachwörter raus („Prüfsumme 82a5 …“ → „Stand vom …“, Prüfsumme nur in den Einzelheiten). Feinschliff aus dem Review: dunkler, schmaler Bildlaufbalken in der Seitenleiste; aktiver Punkt ohne zusätzlichen weißen Fokusrahmen bei Mausbedienung; Einstellung „nur die offene Gruppe aufgeklappt“ (Standard an); leere Zustände mit nächstem Schritt (Ziele-Kachel ohne „–“ und ohne Textwand). |

## Wem welche Datei gehört

| Paket | Dateien |
|---|---|
| R1 | alle `*.tsx` mit Datumsfeldern außer denen von R2–R4 unten; `aufgaben/KontoFormular.tsx`, `seiten/KontenUndBanken.tsx`, `teile/NeuDialog.tsx`, `buchungen/` (Dialog), `bankabruf/Bankzugang.tsx`, `psd2/` (nur Ein-/Ausblenden) |
| R2 | `app/src-tauri/src/sitzung.rs`, `app/src-tauri/src/lib.rs` (nur neue Befehle), neue Befehlsdatei `befehle/speicherort.rs`, `seiten/Sicherung.tsx`, `teile/Entsperren*.tsx`/Startseite, `teile/Kopfleiste.tsx` (nur Pille), Kern: Stand/„vorläufig“-Texte (`rechnen.rs`/`ansicht.rs`-Nachbarn), `import`/`auszug` für den Anfangsstand-Vorschlag |
| R3 | Kern: neues Modul `crates/kern/src/vorschlaege.rs` (+ Untermodule), Anbindung in `erfassen/zu_erledigen.rs`, `kategorien.rs` (Folgefrage nach Zuordnung), `ki/` (Anreicherung); Oberfläche: `vertraege/VertragFormular.tsx` (Vorbelegung), `plan/PostenPanel.tsx` (Vorbelegung), `besitz/` Formular (Vorbelegung), `seiten/Vertraege.tsx` (leerer Zustand), Antworten in `aufgaben/` nur ergänzend |
| R4 | `crates/kern/src/uebergabe.rs`, `steuern/Uebergabe.tsx`, `teile/Seitenleiste.tsx`, `bereiche.ts` (nur falls nötig), `plan/Ziele.tsx`, `stil/` nur für Seitenleiste |
| Zusammenführung | `teile/Dialog.tsx`, `teile/DatumFeld.tsx`, `teile/Meldungen.tsx`, `App.tsx`, Zusammenführen, Review-Dokument |

Bei Überschneidung: nur ergänzend ändern und im Bericht nennen.
