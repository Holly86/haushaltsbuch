# Was ist neu

Kurze Liste je Schritt, neuester zuerst. Das Programm zeigt sie unter Einstellungen › Daten und Sicherung („Programmversion und Neuigkeiten“); sie wird beim Bauen eingebettet.

Aufbau: je Schritt eine Überschrift `## …`, darunter Punkte `- …` in einfachen Sätzen.

## Version 0.10.0 · Schritt 10 · Stimmige Kontostände, lokale KI, neue Optik
- Stand abgleichen: Im Dialog eines Kontos tragen Sie den Stand laut Banking-App ein. Passt er, ist das Konto bis zu diesem Tag belegt („laut Banking-App“) – auch ohne Kontoauszug. Beim ersten Mal rechnet das Programm den Anfangsstand daraus zurück; weicht ein späterer Stand ab, zeigt es die Differenz mit Hilfen (doppelte Umsätze, Lücken). Kontoauszüge bleiben der stärkere Nachweis. Sobald ein so belegter Stand wieder als vorläufig gilt (nach 20 Tagen, einstellbar), erinnert „Zu erledigen“ an den nächsten Abgleich.
- Monatsabschluss: Ein Abgleich mit der Banking-App zählt jetzt als Nachweis für das Monatsende, gekennzeichnet „laut Banking-App“. Widerspricht ein Kontoauszug, gilt der Kontoauszug.
- Lokale KI ohne Kosten: Ein Modell auf dem eigenen PC oder im Heimnetz arbeitet nach dem Einlesen von selbst, in größeren Stapeln und ohne Kostenanzeige. Anbieter mit Kosten bleiben wie bisher.
- „Aufgefallen“ auf dem Start: Das Programm sucht selbst nach Ausreißern, Trends, Preiserhöhungen, nahen Fristen und Prognosen (z. B. Nachzahlung beim Strom). Jede Zahl hat ihren Rechenweg; die KI formuliert nur. „Später“ und „Nicht interessant“ merkt es sich.
- Berichte: Jahresrückblick und ein kurzer Monatsbericht am Monatsanfang (Überblick › Auswertungen und Start).
- Budget-Hochrechnung: Im laufenden Monat zeigt das Monatsblatt, wo ein Budget bei diesem Tempo landet („etwa 520 € von 450 €“).
- Vergleich mit Durchschnittshaushalten gleicher Größe (Zahlen des Statistischen Bundesamts, liegen im Programm).
- Kalender-Datei: Kündigungsfristen, Vertragsenden, große Zahlungen und Steuertermine als Datei für den eigenen Kalender.
- Bons vom Handy: Eine Einrichtungshilfe im Eingang richtet einen Cloud-Ordner ein, in den Sie Fotos von Kassenbons legen.
- Aufgeräumt: Hinweise sind einzeilig und lassen sich mit „Verstanden“ ausblenden, Erklärungen stehen hinter „?“, „vorläufig“ ist ein kleines Zeichen an der Zahl. Module wie Betrieb, Energie oder Nebenkosten lassen sich ausblenden (System › Haushalt). „Zu erledigen“ zeigt das Wichtigste zuerst und fasst Gleichartiges zusammen.
- Neue Optik: klarere Schrift, kantige Formen, Rot nur noch als Marke und für den einen Hauptknopf, Bernstein für alles, was Achtung braucht. Schätzungen stehen als „etwa … €“ in ganzen Euro, glatte Budgets ohne Cent („850 €“); der Rechenweg bleibt genau.
- Befehlsleiste: „Suchen oder fragen“ (Strg K oder „/“) kennt jetzt feste Befehle – zu einer Seite gehen, etwas Neues anlegen, einen Stand abgleichen, eine Regel anlegen, eine Umbuchung vormerken, ein Budget setzen, eine Auswertung zeigen. Was Daten ändert, zeigt erst eine Vorschau; nach „Übernehmen“ gibt es „Rückgängig“. Mit KI genügt ein Satz („Das Tagesgeld steht bei 4.500 €“); ohne KI geht dasselbe über die Liste. Überwiesen wird nie.
- „+ Neu“ öffnet auch mit Strg N; der Pfeil daneben führt direkt zum gewünschten Formular.
- Auswertungen zum Hineinsehen: Die neue Ansicht „Ausgaben durchsehen“ (Überblick › Auswertungen) führt per Klick vom Bereich über Unterbereich und Gegenpartei bis zur einzelnen Buchung. Die Zeilen einer Ebene ergeben genau ihre Summe; „Vorjahr“ und „Durchschnittshaushalt“ lassen sich daneben stellen. Aus den anderen Diagrammen führt „Hineinsehen →“ dorthin.
- Zeitraum im Diagramm wählen: Über die Monatssäulen ziehen (oder klicken, mit der Tastatur: Pfeile und Enter) – alle Zahlen darunter gelten dann für diesen Abschnitt.
- Aktionsmenü an jeder Zeile („…“ oder Rechtsklick): Buchungen zeigen, Budget festlegen, Regel anlegen, Erklären lassen, Wie gerechnet?
- „Erklären lassen“: Das Programm stellt die Belege zu einer Zahl zusammen (größte Teile und Buchungen, Vorjahr, neue Gegenparteien). Eine angebundene KI formuliert daraus einen kurzen Text; jede Zahl darin wird gegen die Belege geprüft, sonst gilt der feste Satz des Programms. Darunter steht, woher Zahlen und Text stammen.
- Budget ziehen: Im Monatsblatt und in „Budgets im Blick“ auf Start zeigt ein Regler am Balken sofort die Wirkung eines anderen Budgets (noch frei, Hochrechnung, übrig laut Plan). Gespeichert wird erst mit „Übernehmen“, danach gibt es „Rückgängig“. Dasselbe über „Budget festlegen“ im Aktionsmenü und über den Befehl „Budget Lebensmittel auf 500 € setzen“ in der Befehlsleiste.
- Diagramme einheitlich: Balken in Tinte, Rot nur als Zeiger, Warnen in Bernstein; ein Monat, der noch läuft, ist schraffiert. Der Vorjahresvergleich stellt nur noch vollständige Zeiträume gegenüber.
- Die Hilfe nennt die neuen Wege unter „Schneller ans Ziel“ und die neuen Tasten.

## Version 0.9.0 · Schritt 9 · Erstattungen, Kredite und Zinsen
- Rücksendungen und Erstattungen gehören jetzt zum Kauf: Eine Gutschrift lässt sich mit der ursprünglichen Ausgabe verbinden und zählt dann in deren Kategorie (netto) statt als Einnahme – in Geld › Buchungen, im Monatsblatt, in Budgets, Auswertungen und im Vorjahresvergleich. Der Rechenweg nennt „davon erstattet“.
- Eindeutige Paare (gleiche Gegenpartei, gleicher Betrag, genau ein Kauf) verbindet das Programm beim Einlesen selbst – sichtbar als „automatisch verbunden“, mit „Lösen“ zurücknehmbar und abschaltbar. Alles andere kommt als Frage nach „Zu erledigen“ („Gutschrift 30,00 € von … – gehört sie zum Kauf vom 05.11.?“). Über Zahlungsdienste wie PayPal wird nie automatisch verbunden.
- Im Buchungsdialog gibt es den Abschnitt „Erstattung“: Gutschriften eines Kaufs, Rest nach Erstattungen, Verbinden und Lösen. Bei aufgeteilten Käufen wählen Sie den Teil; eine volle Erstattung verteilt sich auf alle Teile. Neue Filter „erstattet“ und „Gutschrift ohne Kauf“.
- Ist ein Gegenstand unter Besitz ganz erstattet, gilt er als „zurückgegeben“ – die Rückgabefrist ist damit erledigt.
- Budgets zählen bei aufgeteilten Buchungen jetzt die Teile ihrer Kategorie (wie die Summen je Kategorie).
- Plan › Ziele rechnet Kredite und Ratenkäufe mit: Die Restschuld laut Tilgungsplan steht bei den Schulden, mit Ausblick bis zur letzten Rate („danach frei: 289,00 € im Monat“). Ein Kredit, der schon als Konto geführt wird, zählt nicht doppelt.
- Verträge › Vergleichen zeigt je Kredit den eigenen Zins neben dem Durchschnitt der Deutschen Bundesbank und was der Unterschied bis zum Ende in Euro ausmacht. Ein Durchschnitt ist kein Angebot.
- Neu, was das Programm sendet: Gibt es einen laufenden Kredit mit Zins, holt es höchstens einmal im Monat die öffentlichen Durchschnittszinsen der Bundesbank. Gesendet werden nur die Schlüssel der Zeitreihen, nichts aus dem Haushalt. Abschaltbar unter System › Einstellungen › Berechnung („Marktzinsen der Bundesbank automatisch abrufen“); Einzelheiten in der Datenschutzerklärung.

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
