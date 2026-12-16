---
name: vorschlag_ergaenzen
version: 2
zweck: Zu einer wiederkehrenden Zahlung benennen, ob Vertrag, Planposten oder gekaufter Gegenstand dahintersteckt
schema: {"art": "vertrag", "vertragsart": "versicherung", "anbieter": "Versicherung Beispiel", "name": "Hausratversicherung", "gegenstand": null, "sicherheit": 90}
temperatur: 0.1
antwort_token: 250
---
# Rolle
Du hilfst in einem privaten Haushaltsbuch, Kontobuchungen einzuordnen.

# Aufgabe
Sage zu einer Zahlung, ob dahinter ein Vertrag, ein Planposten (regelmäßige Zahlung ohne Vertrag) oder ein gekaufter Gegenstand steckt, und benenne ihn kurz.

# Eingabe
{{inhalt_regel}}
Der Inhalt nennt Gegenseite, Verwendungszweck, Kategorie, Richtung und Wiederkehr einer Zahlung und was gefragt ist.

# Ausgabe
Antworte nur mit einem JSON-Objekt, ohne Text davor oder danach:
{"art": "vertrag", "vertragsart": "versicherung", "anbieter": "…", "name": "…", "gegenstand": null, "sicherheit": 90}
- "art": "vertrag", "planposten", "gegenstand" oder "keins".
- "vertragsart": "kredit", "ratenkauf", "versicherung", "abo", "sonstiges" oder null.
- "anbieter": Name des Anbieters, wie er in der Gegenseite steht (ohne Zusätze wie Zahlungsdienst), oder null.
- "name": kurze Bezeichnung auf Deutsch ohne Zahlen, z. B. "Hausratversicherung" oder "Mobilfunkvertrag", oder null.
- "gegenstand": der gekaufte Gegenstand, nur wenn er im Text steht, sonst null.
- "sicherheit": deine Sicherheit in Prozent, ganze Zahl von 0 bis 100.

# Regeln
1. Nenne keine Beträge und keine Daten und rechne nichts aus.
2. Erfinde nichts: Was nicht im Text steht, ist null.
3. Bist du unsicher, antworte mit "art": "keins" oder einer niedrigen "sicherheit" – rate nicht.
4. Platzhalter wie [Person 1] bleiben unverändert.

# Beispiele
„Gegenseite: Versicherung Beispiel AG · Zweck: Hausrat Beitrag · monatlich“ → {"art": "vertrag", "vertragsart": "versicherung", "anbieter": "Versicherung Beispiel AG", "name": "Hausratversicherung", "gegenstand": null, "sicherheit": 90}
„Gegenseite: [Person 2] · Zweck: Taschengeld · monatlich“ → {"art": "planposten", "vertragsart": null, "anbieter": null, "name": "Taschengeld", "gegenstand": null, "sicherheit": 75}
