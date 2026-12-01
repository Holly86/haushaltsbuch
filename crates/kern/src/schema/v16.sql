-- Stand 16: S3 · Bankabruf per FinTS (docs/PLAN-SCHRITT-3.md). Nur dieses Arbeitspaket ändert diese Datei.
-- Die PIN wird nie gespeichert. Benutzerkennung und Produktnummer liegen nur in dieser (verschlüsselten) Datei.

-- Bankzugang je Konto. Konten derselben Anmeldung (Adresse, BLZ, Benutzerkennung) werden in einem
-- Dialog mit einer PIN abgerufen.
CREATE TABLE bank_zugang (
    konto_id        INTEGER PRIMARY KEY REFERENCES konto(id),
    blz             TEXT NOT NULL,
    adresse         TEXT NOT NULL,
    benutzerkennung TEXT NOT NULL,
    -- Sicherheitsfunktion des gewählten TAN-Verfahrens, z. B. '942'; leer = noch nicht gewählt.
    tan_verfahren   TEXT NOT NULL DEFAULT '',
    -- Name des TAN-Geräts, nur wenn die Bank ihn verlangt.
    tan_medium      TEXT NOT NULL DEFAULT '',
    -- Von der Bank vergebene Kundensystem-ID dieses Programms; leer = noch nicht synchronisiert.
    system_id       TEXT NOT NULL DEFAULT '',
    -- Konto bei der Bank (IBAN aus der Kontenliste der Bank); leer = IBAN des Kontos.
    bank_iban       TEXT NOT NULL DEFAULT '',
    bankname        TEXT NOT NULL DEFAULT '',
    -- Von der Bank gemeldete TAN-Verfahren und Konten (JSON), zur Auswahl im Bankzugang.
    verfahren_json  TEXT NOT NULL DEFAULT '[]',
    konten_json     TEXT NOT NULL DEFAULT '[]',
    geprueft        TEXT,
    erstellt        TEXT NOT NULL
);

-- Jeder Abruf eines Kontos: Zeitraum, Ergebnis und der Saldo, den die Bank gemeldet hat
-- (zum Vergleich; der Nachweis bleibt der Kontoauszug).
CREATE TABLE bank_abruf (
    id              INTEGER PRIMARY KEY,
    konto_id        INTEGER NOT NULL REFERENCES konto(id),
    zeitpunkt       TEXT NOT NULL,
    tag             TEXT NOT NULL,
    von             TEXT NOT NULL,
    bis             TEXT NOT NULL,
    herkunft_id     INTEGER REFERENCES herkunft(id),
    format          TEXT NOT NULL,
    neu             INTEGER NOT NULL DEFAULT 0,
    schon_vorhanden INTEGER NOT NULL DEFAULT 0,
    bank_saldo_cent INTEGER,
    saldo_tag       TEXT,
    text            TEXT NOT NULL
);
CREATE INDEX bank_abruf_konto ON bank_abruf(konto_id, bis);

-- Wird ein Konto gelöscht (nur ohne Buchungen möglich), verschwinden Zugang und Abrufliste mit.
CREATE TRIGGER bank_zugang_konto_geloescht AFTER DELETE ON konto
BEGIN
    DELETE FROM bank_zugang WHERE konto_id = OLD.id;
    DELETE FROM bank_abruf WHERE konto_id = OLD.id;
END;
