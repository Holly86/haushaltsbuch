# Oberfläche (Schritt 0)

Die Oberfläche des Haushaltsbuchs: Vite + React + TypeScript, eigenes CSS, die Schriften (Bricolage Grotesque, Instrument Sans, JetBrains Mono) liegen im Programm
(kein Netzaufruf zur Laufzeit). Sie rechnet nichts und formatiert keine Beträge – alle Texte kommen fertig
aus dem Kern (siehe `src/vertrag.ts`).

## Aufbau

| Ort | Inhalt |
| --- | --- |
| `src/vertrag.ts` | Schnittstelle zum Kern (fest vorgegeben, hier nicht ändern) |
| `src/api.ts` | `aufrufen(befehl, args)` – im Programm über Tauri, im Browser über den Vorschau-Modus. Fehler kommen immer als `Fehlermeldung`; angezeigt wird nur deren `text` |
| `src/vorschau.ts` | Vorschau-Modus: antwortet aus `public/vorschau-daten.json` und spielt Zustände nach |
| `src/App.tsx` | Zustand holen, Entsperren oder Programmrahmen zeigen, automatisches Sperren, Kopfzeile |
| `src/bereiche.ts` | Bereiche der Seitenleiste (Titel, Symbol) und `?seite=…` |
| `src/ansicht.ts` | `useAnsicht(...)`: holt eine Ansicht aus dem Kern |
| `src/seiten/` | Entsperren, Start, Konten, Sicherung, Platzhalter |
| `src/teile/` | Seitenleiste, Seitenpanel, Rechenweg, Reiter, Hinweisfenster, Pfad, Symbol |
| `src/stil/farben-und-masse.css` | Gestaltungs-Grundlage: alle Farben (hell und dunkel), Schriften, Schriftgrößen, Abstände, Formen, Schatten und Zeiten als CSS-Variablen |
| `src/stil/schriften/` | die drei mitgelieferten Schriften (woff2) mit ihren Lizenztexten (OFL) |
| `src/stil/oberflaeche.css` | Rahmen, Knöpfe, Felder, Tabellen, Zeichen (benutzt nur die Variablen) |
| `src/stil/bausteine.css` | Dialog, Abschnitt, „?“, Kennzahl, Meldungen, Kalender, Hinweise, Menü, Umschalter |
| `src/stil/diagramm.css` | Grundstil aller Diagramme: Achse, Raster, Balken, Hervorhebung, Vergleichsmarke, Schraffur (`.dg-*`, `--dg-*`) |
| `src/stil/bewegung.css`, `src/teile/bewegung.ts` | Bewegung: Einblenden, gestaffeltes Erscheinen, Aufklappen, Ausblenden; aus bei „weniger Bewegung“ |
| `src/teile/Knopf.tsx` | Knopf in vier Stufen, Tastenkürzel im Knopf, geteilter Knopf mit Menü |
| `tests/ui/` | Playwright-Tests, Ausgangsbilder in `tests/ui/bilder/` |

Jede angezeigte Kennzahl trägt `data-kennzahl="<schluessel>"`. Der eine rote Hauptknopf eines Bereichs hat
die Klasse `knopf--haupt`.

## Vorschau starten (ohne Programmkern)

```
npm install
npm run vorschau        # http://localhost:1420
```

Steuerung über die Adresse:

- `?zustand=gesperrt` (Standard) · `fremd` (woanders geöffnet) · `neu` (noch keine Datei) · `offen`
- `&seite=start|eingang|konten|plan|vertraege|besitz|steuern|ki|sicherung` (auch `geld`, `einstellungen`)
- `&nurlesen=1` – nur zum Ansehen geöffnet (mit `zustand=offen`)
- `&veraltet=1` – fremde Sperre ist vermutlich übrig geblieben (mit `zustand=fremd`)

Die Passphrase in der Vorschau ist `beispielhaushalt`.

Beispieldaten neu aus dem Kern erzeugen: `npm run vorschau-daten`. Das schreibt `public/vorschau-daten.json` (je Schlüssel eine Zeile) und die großen Szenarien nach `public/vorschau-daten/szenario-<name>.json`; beides gehört zusammen ins Repository.

## Bauen

```
npm run build           # TypeScript-Prüfung (strict) und Vite-Build nach dist/
npm run tauri dev       # Programmfenster, sobald app/src-tauri vorhanden ist
```

## Tests

```
npm run test:ui
```

Playwright startet die Vorschau selbst. Als Browser dient `/usr/bin/google-chrome`; ein anderer Pfad lässt
sich mit der Umgebungsvariable `PW_CHROME` angeben. Gibt es die Datei nicht, nimmt Playwright sein eigenes
Chromium (`npx playwright install chromium`).

**Die Vergleichsbilder entstehen mit „Chrome for Testing“ 153.0.8010.12.** Andere Chrome-Fassungen zeichnen Schrift
minimal anders, und Bildvergleiche schlagen dann fehl. Der Prüflauf auf GitHub lädt genau diese Fassung
(`npx @puppeteer/browsers install chrome@153.0.8010.12`). Wechselt man sie, alle Bilder bewusst neu aufnehmen.

Geprüft wird: Bildvergleich (1440×900), gleiche Kennzahl = gleicher Text, kein seitliches Überlaufen bei
900 px, nichts Unterstrichenes, höchstens ein Hauptknopf je Seite, Entsperren, Tastaturbedienung,
automatisches Sperren.

## Bildvergleich aktualisieren

Nach einer gewollten Änderung am Aussehen:

```
npm run test:ui -- bilder --update-snapshots=all
```

Danach die PNGs in `tests/ui/bilder/` ansehen und mit einchecken. (`--update-snapshots` ohne `=all`
schreibt nur Bilder neu, deren Abweichung über der Toleranz liegt.) Die Bilder hängen von Browser und
Betriebssystem ab – auf einem anderen System einmal neu erzeugen.
