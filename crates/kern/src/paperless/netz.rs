//! Der einzige Weg dieses Moduls ins Netz: **lesende** Abfragen (GET) an Paperless-ngx.
//!
//! Hier gibt es bewusst keine Funktion, die etwas sendet oder ändert (kein POST, PATCH, PUT,
//! DELETE). Wer eine solche ergänzen will: Das Haushaltsbuch ändert in Paperless nie etwas.

use std::time::Duration;

/// Warum eine Abfrage nichts geliefert hat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fehlschlag {
    /// Keine Verbindung (Rechner aus, kein Netz, Zeit abgelaufen). Kein Fehler: später nachholen.
    NichtErreichbar,
    /// Paperless hat geantwortet, aber abgelehnt (Statuscode).
    Status(u16),
    /// Die Antwort kam nicht vollständig an oder hat nicht die erwartete Form.
    Unlesbar,
    /// Die Datei ist größer, als der Eingang aufnimmt.
    ZuGross,
}

impl Fehlschlag {
    /// Verständlicher Satz ohne Fachwörter und ohne Zugangsdaten.
    pub fn text(&self) -> String {
        match self {
            Fehlschlag::NichtErreichbar => "Paperless ist gerade nicht erreichbar.".into(),
            Fehlschlag::Status(401 | 403) => {
                "Paperless lehnt den Zugang ab. Bitte das Token prüfen.".into()
            }
            Fehlschlag::Status(404) => {
                "Unter dieser Adresse antwortet kein Paperless. Bitte die Adresse prüfen.".into()
            }
            Fehlschlag::Status(s @ 500..=599) => {
                format!("Paperless hat eine Störung gemeldet (Fehler {s}).")
            }
            Fehlschlag::Status(s) => format!("Paperless hat die Abfrage abgelehnt (Fehler {s})."),
            Fehlschlag::Unlesbar => {
                "Die Antwort von Paperless hat nicht die erwartete Form.".into()
            }
            Fehlschlag::ZuGross => "Die Datei ist größer als 50 MB.".into(),
        }
    }
}

/// Eine geprüfte Adresse von Paperless.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adresse {
    /// Ohne Schrägstrich am Ende, z. B. `https://paperless.beispiel.example`.
    pub basis: String,
    /// `http://` im Heimnetz: Das Token geht unverschlüsselt über das Netz.
    pub unverschluesselt: bool,
}

/// Der Hinweis, der bei einer unverschlüsselten Adresse im Heimnetz immer dabeisteht.
pub const HINWEIS_UNVERSCHLUESSELT: &str = "Achtung: Diese Adresse ist nicht verschlüsselt (http://). Token und Dokumente gehen lesbar durch Ihr Heimnetz. Das ist nur in Ordnung, wenn Paperless im eigenen Netz steht und Sie diesem Netz vertrauen. Besser ist eine Adresse mit https://.";

fn rechnername(rest: &str) -> &str {
    let ende = rest.find('/').unwrap_or(rest.len());
    let mit_port = &rest[..ende];
    if let Some(innen) = mit_port.strip_prefix('[') {
        return innen.split(']').next().unwrap_or_default();
    }
    mit_port.rsplit_once(':').map_or(mit_port, |(name, port)| {
        if port.bytes().all(|b| b.is_ascii_digit()) {
            name
        } else {
            mit_port
        }
    })
}

fn ist_dieser_pc(name: &str) -> bool {
    name == "localhost" || name == "::1" || ist_ipv4(name).is_some_and(|ip| ip[0] == 127)
}

fn ist_ipv4(name: &str) -> Option<[u8; 4]> {
    let teile: Vec<&str> = name.split('.').collect();
    if teile.len() != 4 {
        return None;
    }
    let mut ip = [0u8; 4];
    for (i, t) in teile.iter().enumerate() {
        ip[i] = t.parse().ok()?;
    }
    Some(ip)
}

/// Gehört der Name zum eigenen Netz (private Adressen, Namen ohne Punkt, übliche Heimnetz-Endungen)?
fn ist_heimnetz(name: &str) -> bool {
    if let Some(ip) = ist_ipv4(name) {
        return ip[0] == 10
            || (ip[0] == 192 && ip[1] == 168)
            || (ip[0] == 172 && (16..=31).contains(&ip[1]))
            || (ip[0] == 169 && ip[1] == 254)
            || (ip[0] == 100 && (64..=127).contains(&ip[1]));
    }
    if name.contains(':') {
        // IPv6: nur eigene (fc00::/7) und verbindungslokale (fe80::/10) Adressen.
        let n = name.to_lowercase();
        return n.starts_with("fc")
            || n.starts_with("fd")
            || n.starts_with("fe8")
            || n.starts_with("fe9")
            || n.starts_with("fea")
            || n.starts_with("feb");
    }
    let n = name.to_lowercase();
    !n.is_empty()
        && (!n.contains('.')
            || [
                ".local",
                ".lan",
                ".home",
                ".internal",
                ".fritz.box",
                ".home.arpa",
                ".intern",
            ]
            .iter()
            .any(|e| n.ends_with(e)))
}

/// Prüft die Adresse von Paperless.
///
/// - `https://…` geht immer.
/// - `http://` zu diesem PC (`localhost`, `127.0.0.1`) geht ohne Hinweis.
/// - `http://` ins eigene Heimnetz geht mit deutlichem Hinweis (Paperless läuft dort oft ohne
///   Verschlüsselung).
/// - `http://` ins Internet wird abgelehnt.
pub fn adresse_pruefen(adresse: &str) -> Result<Adresse, String> {
    let mut a = adresse.trim().trim_end_matches('/');
    // Wer die Adresse der Schnittstelle einträgt, meint dasselbe.
    a = a.strip_suffix("/api").unwrap_or(a);
    let unzulaessig = a
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || "@?#\\\"<>".contains(c));
    let (verschluesselt, rest) = if let Some(r) = a.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = a.strip_prefix("http://") {
        (false, r)
    } else {
        return Err(
            "Die Adresse muss mit https:// oder http:// beginnen, so wie sie im Browser steht."
                .into(),
        );
    };
    let name = rechnername(rest);
    if unzulaessig || name.is_empty() || a.len() > 300 {
        return Err("Diese Adresse ist nicht gültig. Bitte nur die Adresse von Paperless eintragen, ohne Benutzername und ohne Zusätze.".into());
    }
    if verschluesselt || ist_dieser_pc(name) {
        return Ok(Adresse {
            basis: a.to_string(),
            unverschluesselt: false,
        });
    }
    if ist_heimnetz(name) {
        return Ok(Adresse {
            basis: a.to_string(),
            unverschluesselt: true,
        });
    }
    Err("Über das Internet geht es nur verschlüsselt: Bitte eine Adresse mit https:// eintragen. Ohne Verschlüsselung (http://) sind nur Adressen im eigenen Heimnetz erlaubt.".into())
}

/// Macht aus einem Wert einen sicheren Teil einer Adresse (`+` → `%2B` usw.).
pub fn kodieren(wert: &str) -> String {
    let mut aus = String::with_capacity(wert.len());
    for b in wert.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            aus.push(b as char);
        } else {
            aus.push_str(&format!("%{b:02X}"));
        }
    }
    aus
}

/// Zugang für lesende Abfragen. Bewusst ohne `Debug`: das Token darf in keiner Ausgabe landen.
#[derive(Clone)]
pub struct Zugang {
    pub basis: String,
    pub token: String,
    pub zeitlimit: Duration,
}

impl Zugang {
    /// Liest `<basis><pfad>` (GET). Höchstens `hoechstens` Bytes.
    pub fn lesen(&self, pfad: &str, hoechstens: u64) -> Result<Vec<u8>, Fehlschlag> {
        // Die Adresse wurde beim Speichern geprüft; hier noch einmal, damit nie etwas an eine
        // ungeprüfte Adresse geht.
        let adresse = adresse_pruefen(&self.basis).map_err(|_| Fehlschlag::NichtErreichbar)?;
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(self.zeitlimit))
            .http_status_as_error(false)
            .max_redirects(3)
            .build()
            .into();
        let mut antwort = agent
            .get(format!("{}{pfad}", adresse.basis))
            .header("Authorization", format!("Token {}", self.token))
            .header("Accept", "application/json; version=5")
            .call()
            .map_err(|_| Fehlschlag::NichtErreichbar)?;
        let status = antwort.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(Fehlschlag::Status(status));
        }
        antwort
            .body_mut()
            .with_config()
            .limit(hoechstens)
            .read_to_vec()
            .map_err(|e| match e {
                ureq::Error::BodyExceedsLimit(_) => Fehlschlag::ZuGross,
                _ => Fehlschlag::Unlesbar,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adresse_verschluesselt_lokal_oder_heimnetz() {
        let gut = |a: &str| adresse_pruefen(a).unwrap();
        assert_eq!(
            gut(" https://paperless.beispiel.example/ ").basis,
            "https://paperless.beispiel.example"
        );
        assert!(!gut("https://paperless.beispiel.example").unverschluesselt);
        assert_eq!(
            gut("https://beispiel.example/paperless/api/").basis,
            "https://beispiel.example/paperless"
        );
        // Dieser PC: ohne Hinweis.
        assert!(!gut("http://localhost:8000").unverschluesselt);
        assert!(!gut("http://127.0.0.1:8000").unverschluesselt);
        // Heimnetz: erlaubt, aber mit Hinweis.
        for a in [
            "http://192.168.178.20:8000",
            "http://10.0.0.5",
            "http://172.20.1.1:8000",
            "http://nas:8000",
            "http://paperless.fritz.box",
            "http://paperless.local:8000",
            "http://[fd00::1]:8000",
        ] {
            assert!(gut(a).unverschluesselt, "{a}");
        }
        // Internet ohne Verschlüsselung: nein.
        for a in [
            "http://paperless.beispiel.example",
            "http://8.8.8.8:8000",
            "http://172.32.0.1",
            "http://localhost.boese.example",
            "http://192.168.1.1.boese.example",
        ] {
            assert!(adresse_pruefen(a).is_err(), "{a}");
        }
        // Keine Zugangsdaten oder Zusätze in der Adresse.
        for a in [
            "",
            "paperless.local",
            "https://",
            "https://benutzer:geheim@beispiel.example",
            "https://beispiel.example/?token=1",
            "ftp://nas",
        ] {
            assert!(adresse_pruefen(a).is_err(), "{a}");
        }
    }

    #[test]
    fn werte_fuer_die_adresse_kodieren() {
        assert_eq!(
            kodieren("2026-12-01T10:15:00.5+01:00"),
            "2026-12-01T10%3A15%3A00.5%2B01%3A00"
        );
    }
}
