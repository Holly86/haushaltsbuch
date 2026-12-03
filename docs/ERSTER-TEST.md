# Erster Test auf dem eigenen Windows-PC

Diese Liste führt einmal durch alles, was sich nur auf einem echten PC mit echten Daten prüfen lässt. Reihenfolge einhalten: erst Beispielhaushalt, dann eigene Daten.

**Wichtig:** Echte Kontoauszüge, Namen, IBAN und Beträge gehören nicht ins Repository, nicht in Issues und nicht in Screenshots, die geteilt werden. Fehler bitte in Worten beschreiben („Saldenprobe beim Auszug der Bank X stimmt nicht, Differenz unter 1 €“) oder mit geschwärzten Bildern.

## 1. Installieren
- [ ] Unter GitHub › Actions › letzter grüner Lauf von „Prüfen“ das Artefakt `haushaltsbuch-installer-windows` herunterladen und entpacken.
- [ ] Installer starten. Windows SmartScreen warnt, weil der Installer nicht signiert ist („Weitere Informationen › Trotzdem ausführen“).
- [ ] Programm startet; Fenster lässt sich verkleinern, ohne dass etwas seitlich überläuft.

## 2. Beispielhaushalt (ohne echte Daten)
- [ ] „Beispielhaushalt ansehen“ öffnen und jede Seite einmal anklicken: Start, Eingang, Geld, Plan, Verträge, Besitz, Steuern, KI und Automatik, Einstellungen.
- [ ] Einstellungen › Darstellung: hell / dunkel / wie Windows und große Schrift ausprobieren.
- [ ] Strg K (Suche) und ein paar „→“-Sprünge aus „Zu erledigen“.
- [ ] Auffälliges notieren (Texte, Darstellung, Langsamkeit).

## 3. Eigener Haushalt
- [ ] Neuen Haushalt anlegen, **Passphrase notieren und sicher aufbewahren** – ohne sie ist die Datei nicht lesbar.
- [ ] Einstellungen › Haushalt: Personen und Bundesland. Einstellungen › Konten und Banken: Konten anlegen (Anfangsdatum und Anfangsstand vom Auszug).
- [ ] Einstellungen › Daten und Sicherung: Sicherungsziel wählen, „Jetzt sichern“, eine Ansichtsfassung speichern und im Browser öffnen.

## 4. Kontoauszüge und Exporte
- [ ] Je Bank einen PDF-Kontoauszug in den Eingang ziehen: Umsätze gelesen? Saldenprobe stimmt?
- [ ] Je Bank einen CSV- oder Excel-Export (`.xlsx`): erkannt oder Spaltenzuordnung nötig? Derselbe Zeitraum zweimal → keine Doppelten.
- [ ] Einen eingescannten Auszug oder ein Handyfoto: liest die Windows-Texterkennung etwas?
- [ ] Fremdwährungskonto (falls vorhanden): Kurs eintragen, Summe „Auf allen Konten“ prüfen.

## 5. Belege, Zähler, Ordner
- [ ] Ein Kassenbon, eine Rechnung, ein Garantieschein in den Eingang – landen sie im Besitz?
- [ ] Foto eines Stromzählers (Zähler vorher unter Besitz › Energie anlegen): „Foto ablesen“ – Stand richtig gelesen?
- [ ] KI und Automatik › Ordner: Kamera-Upload-Ordner (OneDrive/Dropbox) oder NAS-Ordner wählen, ein Foto hineinlegen, nach ein paar Minuten im Eingang?
- [ ] Optional Paperless (KI und Automatik › Paperless): Adresse und Token eines nur lesenden Benutzers, „Verbindung prüfen“.

## 6. Exporte aus Apps
- [ ] Einen Export aus Finanzguru oder finanzblick (CSV/Excel) in den Eingang ziehen: dem richtigen Konto zugeordnet? Umsätze, die schon aus dem Kontoauszug da sind, nicht doppelt?
- [ ] Hinweis: Einen direkten Abruf bei der Bank gibt es nicht mehr – Umsätze kommen über Kontoauszüge, Exporte, den beobachteten Ordner, Paperless oder von Hand.

## 7. KI (optional)
- [ ] KI und Automatik › Anbindung: eigenen API-Schlüssel eintragen, Monatsbudget setzen, „Verbindung testen“.
- [ ] Im Protokoll prüfen, was geschwärzt gesendet wurde; einen automatischen Schritt zurücknehmen.

## 8. Update und Deinstallation
- [ ] Nach dem nächsten grünen Lauf den neuen Installer über die installierte Fassung installieren: Haushalt öffnet sich, nichts fehlt, Einstellungen › Daten und Sicherung zeigt die neue Version.
- [ ] Deinstallieren: Die Haushaltsdatei in `Dokumente\Haushaltsbuch` bleibt erhalten. Danach wieder installieren und öffnen.

## Rückmeldung
Für jeden Punkt reicht: ✓ / ✗ und ein Satz. Was hakt, wird im nächsten Schritt behoben.
