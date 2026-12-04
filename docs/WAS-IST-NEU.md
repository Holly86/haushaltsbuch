# Was ist neu

Kurze Liste je Schritt, neuester zuerst. Das Programm zeigt sie unter Einstellungen › Daten und Sicherung („Programmversion und Neuigkeiten“); sie wird beim Bauen eingebettet.

Aufbau: je Schritt eine Überschrift `## …`, darunter Punkte `- …` in einfachen Sätzen.

## Version 0.8.0 · Schritt 8 · Die KI arbeitet mit
- Nach jedem Einlesen ordnet die KI die neuen Buchungen selbst ein, ordnet Vertragsvorschläge ein und legt Rückfragen in „Zu erledigen“. Mit einem kostenlosen (lokalen) Modell geschieht das automatisch, bei Anbietern mit Kosten fragt das Programm vorher (System › KI und Automatik).
- „Suchen oder fragen“ (Strg K): Fragen wie „Was habe ich für Tanken ausgegeben?“ oder „Lege einen Vertrag für die neue Handyrechnung an“ beantwortet der Assistent mit Zahlen aus dem Programm oder einem vorausgefüllten Formular. Geändert wird erst, wenn Sie speichern; Zahlungen und Kündigungen löst er nie aus.
- Geld › Vorschau zeigt den Kontostand in 3, 6 und 12 Monaten mit Spanne und spätere Engpässe mit einem Vorschlag.
- Plan › Rücklagen rechnet für Jahres- und Quartalszahlungen den Monatsbetrag zum Zurücklegen; Plan › Was wäre wenn versteht Fragen wie „Was, wenn die Miete ab März um 80 € steigt?“.
- Schlagwörter an Buchungen (z. B. „Urlaub 2026“), Auswertungen nach Schlagwort, „Nicht im Plan“ als Liste, Vergleich mit dem Vorjahr und Export als CSV oder Bild.
- Neue Seite Steuern › Jahresabschluss: geführte Liste je Person und Betrieb mit erwarteten Bescheinigungen, Abgabefrist und Fortschritt bis zur Übergabe an WISO.
- Updates: Das Programm sucht beim Start nach einer neuen Version und aktualisiert sich auf Wunsch – vorher sichert es die Haushaltsdatei.

## Schritt 7 · KI als Begleiter
- Fast alles wird automatisch zugeordnet: eingebautes Händlerwissen (Tankstellen, Supermärkte, Drogerien, Streaming, Mobilfunk …) ohne KI, danach die KI je Gegenpartei. Ist sie unsicher, stellt sie eine Rückfrage; passt keine Kategorie, legt sie eine neue an (gekennzeichnet, zurücknehmbar).
- In Geld › Buchungen zeigt ein kleines Zeichen „KI“ oder „Händler“, was automatisch zugeordnet wurde; der Filter „Herkunft“ zeigt genau diese Buchungen, „Stimmt so“ bestätigt.
- Lokale KI-Modelle (Ollama, LM Studio) auf dem eigenen PC oder im Heimnetz, ohne Kostenangaben. Die KI arbeitet im Hintergrund, ohne die Datei zu sperren; unten rechts stehen Fortschritt, Wartezeit und „Abbrechen“.
- Keine Seite bleibt mehr leer: Ladebalken, „Lädt …“ und bei Fehlern „Erneut laden“.
- Umbuchungen zwischen eigenen Konten werden zuverlässiger erkannt (auch über Personen, Kartennummern, eigene Konten außerhalb des Programms) und zählen nie als Ausgabe; regelmäßige Umbuchungen schlägt das Programm zum Planen vor, sie wirken in der Vorschau beider Konten.
- Kreditkarten mit maskierter Kartennummer statt IBAN; jedes Konto mit Bankzeichen, auf Wunsch mit eigenem Bild.
- Neue Seite Überblick › Auswertungen: Ausgaben nach Kategorie, Einnahmen und Ausgaben, Kontostand im Verlauf und mehr – jeder Wert zeigt die Buchungen dahinter. „Was möchten Sie wissen?“ übersetzt eine Frage in eine Auswertung (gerechnet wird immer im Programm).
- Start anpassen: Kacheln ein- und ausblenden, umsortieren, Auswertungen als Kachel.
- Vertragsvorschläge gruppiert und sortiert, mehrere auf einmal anlegen, übersichtlicher Dialog mit Hinweis bei Betragsänderung.
- Eine Zahl für „Überschuss“ überall (Monatsblatt, Auswertungen, Start); „Übrig laut Plan“ heißt jetzt auch so.

## Schritt 6 · Sicher im Alltag
- Popups schließen nur noch, wenn man es will (Speichern, Esc, Klick auf den abgedunkelten Hintergrund); jedes Datumsfeld hat einen Kalender.
- Nach jedem Speichern kommt unten rechts eine kurze Meldung – nach dem Zuordnen einer Kategorie mit „Rückgängig“.
- Speicherort der Haushaltsdatei frei wählbar, mit Hinweis, wenn ein Ordner mit OneDrive abgeglichen wird, und sicherem Umzug.
- „vorläufig“ sagt jetzt, warum und was hilft; der Anfangsstand lässt sich aus dem ersten Kontoauszug übernehmen.
- Aus Buchungen schlägt das Programm Verträge, Planposten und Gegenstände vor, mit fertig ausgefülltem Formular; nach dem Zuordnen fragt es kurz nach („Vertrag anlegen …“ oder „Nein, kein Vertrag“).
- Übergabe an WISO mit den Belegen als Dateien für die Steuer-Box und einer Schritt-für-Schritt-Anleitung.
- Geld › Konten hat einen eigenen Knopf „+ Konto hinzufügen“.
- Bankabruf (FinTS) und PSD2 entfernt – Daten kommen über Kontoauszüge und Exporte (CSV, camt, Excel aus Bank, Finanzguru oder finanzblick), den beobachteten Ordner, Paperless und von Hand. Konten, die bisher abgerufen wurden, gelten als „nur Kontoauszüge“; gespeicherte Bank-Zugangsdaten werden beim Öffnen gelöscht, schon abgerufene Umsätze bleiben.

## Übersichtlicher (nach der Vorlage KITTEN)
- Feste Kopfleiste oben: Haushalt, Zeitraum und Person der Seite, Suche, „+ Neu“ und ein Menü mit Darstellung, Hilfe und Sperren.
- Seitenleiste mit Menügruppen zum Auf- und Zuklappen; die früheren Reiter sind Unterseiten. Mit ☰ lässt sie sich einklappen.
- Lange Seiten zeigen nur noch das Wichtigste; der Rest steht in aufklappbaren Abschnitten mit Kurzzeile.
- Bearbeiten, Anlegen, Einstellungen und Rechenwege öffnen als Fenster in der Mitte. Ein Klick auf eine Kennzahl zeigt, wie sie gerechnet ist.
- Erklärungen hinter einem kleinen „?“; Eingabefelder leicht getönt; neue Seite Hilfe.
- Paperless, beobachteter Ordner, KI-Anbindung und Bank-Produktnummer an einem Ort: System › Anbindungen.
- Start mit vier Kacheln: neu „Diesen Monat übrig“ (laut Plan) und „Offene Fristen“ (ein Klick zeigt die Liste).
- Monat, Person und Jahr bleiben beim Wechsel zwischen Buchungen, Monatsblatt, Monatsabschluss, Steuermappe, Betrieben und Übergabe gleich; ist ein älterer Monat noch offen, sagt der Monatsabschluss es.

## Schritt 5 · Lücken schließen
- Excel-Exporte der Bank (.xlsx) lassen sich wie CSV einlesen.
- Zählerstand per Foto ablesen.
- Ein beobachteter Ordner (z. B. Kamera-Upload vom Handy) bringt neue Dateien in den Eingang.

## Schritt 4 · Einstellen, vergleichen, erklären
- Ansichtsfassung: der Haushalt als eine verschlüsselte HTML-Datei, lesbar ohne Installation in jedem Browser – auf Wunsch mit jeder Sicherung.
- Programmversion und diese Neuigkeiten stehen unter Daten und Sicherung.
- Alle Einstellungen an einem Ort, mit Klartext und „Standard wiederherstellen“; hell, dunkel oder wie Windows.
- Versicherungen und Kredite mit belegten Marktdaten vergleichen, Maßnahmen gemeinsam rechnen und ihre Wirkung messen.
- Die KI erklärt Zahlen in Sätzen; automatische Schritte lassen sich im Protokoll zurücknehmen.
- Konten in fremder Währung mit belegten Kursen.

## Schritt 3 · Steuern, Betriebe, Bankabruf
- Steuermappe je Person und Jahr mit Prüfliste; Übergabe an WISO je Jahr.
- Betriebe mit Einnahmen-Überschuss-Rechnung, Forderungen und Anlagen.
- Umsätze direkt von der Bank abrufen (FinTS, nur lesend) oder über einen PSD2-Dienst.
- Dokumente aus Paperless-ngx abholen; Nebenkostenabrechnungen prüfen.

## Schritt 2 · Vorausplanen, abschließen, absichern
- Rücklagen getrennt vom freien Geld, „Was wäre wenn“ und „Leisten wir uns das?“.
- Monatsabschluss centgenau je Konto mit Nachweis.
- Verträge, Kredite und Versicherungen mit Fristen; Wächter für neue oder doppelte Lastschriften.
- Käufe mit Garantien, Zähler und Energie; Suche über alles (Strg K).
- KI mit Schwärzen, Budget und Rückfrage.

## Schritt 1 · Daten rein, Geld im Griff
- Eingang für Kontoauszüge und Exporte, ohne doppelte Buchungen.
- Buchungen mit Kategorien, Regeln, Aufteilen und Umbuchungen.
- Eine Liste „Zu erledigen“ auf dem Start.
- Monatsplan und Vorschau: Reicht das Geld bis zum nächsten Eingang?
- Verschlüsselte Haushaltsdatei, Sicherung auf USB-Stick oder NAS.
