-- Stand 29: Schritt 7 · Paket B Konten und Laden.
--
-- Kreditkarten haben statt einer IBAN eine Kartennummer. Gespeichert wird sie nur maskiert
-- (erste sechs und letzte vier Ziffern, z. B. „5100 00•• •••• 4711“); über die Endziffern
-- findet der Eingang Abrechnungen und Exporte der Karte.
ALTER TABLE konto ADD COLUMN kartennummer TEXT;

-- Eigenes Bild je Konto (vom Nutzer hochgeladen, auf 96 px verkleinert). Liegt wie alles
-- andere verschlüsselt in der Haushaltsdatei. Ohne Bild zeigt das Programm ein Bankzeichen
-- (Kürzel der Bank im farbigen Kreis) – echte Logos von Banken liefert es nicht mit.
CREATE TABLE konto_bild (
    konto_id INTEGER PRIMARY KEY REFERENCES konto(id) ON DELETE CASCADE,
    art      TEXT NOT NULL CHECK (art IN ('image/png', 'image/jpeg', 'image/webp')),
    inhalt   BLOB NOT NULL
);
