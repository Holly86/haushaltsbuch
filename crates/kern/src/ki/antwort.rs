//! Schritt 7 · K: Antworten der KI robust lesen.
//!
//! Lokale Modelle (z. B. DeepSeek über Ollama oder LM Studio) halten sich selten an „nur JSON“:
//! Sie denken laut (`<think>…</think>`), schreiben einen Satz davor („Hier ist das Ergebnis:“),
//! setzen das JSON in einen Codeblock oder antworten mit einer bloßen Liste. Hier wird daraus das
//! eine JSON-Objekt gesucht. Was darin steht, prüft danach jede Aktion selbst – gegen harte Fakten.

use serde_json::{Value, json};

/// Entfernt Denk-Text: alles zwischen `<think>` und `</think>` (auch mehrfach). Fehlt der Anfang
/// (manche Server schicken nur das Ende), gilt alles vor `</think>` als Denk-Text; fehlt das Ende,
/// alles ab `<think>`.
pub fn denktext_entfernen(text: &str) -> String {
    let mut rest = text;
    if let Some(ende) = rest.find("</think>")
        && !rest[..ende].contains("<think>")
    {
        rest = &rest[ende + "</think>".len()..];
    }
    let mut aus = String::with_capacity(rest.len());
    loop {
        match rest.find("<think>") {
            Some(anfang) => {
                aus.push_str(&rest[..anfang]);
                match rest[anfang..].find("</think>") {
                    Some(ende) => rest = &rest[anfang + ende + "</think>".len()..],
                    None => break,
                }
            }
            None => {
                aus.push_str(rest);
                break;
            }
        }
    }
    aus
}

/// Alle vollständigen JSON-Werte (Objekte und Listen) auf oberster Ebene, in Reihenfolge.
fn kandidaten(text: &str) -> Vec<Value> {
    let zeichen: Vec<(usize, char)> = text.char_indices().collect();
    let mut gefunden = Vec::new();
    let mut i = 0;
    while i < zeichen.len() {
        let (anfang, c) = zeichen[i];
        if c != '{' && c != '[' {
            i += 1;
            continue;
        }
        // Passendes Ende suchen; Klammern in Zeichenketten zählen nicht.
        let mut tiefe = 0i32;
        let mut in_text = false;
        let mut maskiert = false;
        let mut ende = None;
        for (j, &(pos, z)) in zeichen.iter().enumerate().skip(i) {
            if in_text {
                match z {
                    _ if maskiert => maskiert = false,
                    '\\' => maskiert = true,
                    '"' => in_text = false,
                    _ => {}
                }
                continue;
            }
            match z {
                '"' => in_text = true,
                '{' | '[' => tiefe += 1,
                '}' | ']' => {
                    tiefe -= 1;
                    if tiefe == 0 {
                        ende = Some((j, pos + z.len_utf8()));
                        break;
                    }
                }
                _ => {}
            }
        }
        match ende {
            Some((j, bis)) => match serde_json::from_str::<Value>(&text[anfang..bis]) {
                Ok(wert) => {
                    gefunden.push(wert);
                    i = j + 1;
                }
                Err(_) => i += 1,
            },
            None => i += 1,
        }
    }
    gefunden
}

/// Sucht das JSON-Objekt einer Antwort. Reihenfolge: Denk-Text weg → genau ein JSON? → Codeblock →
/// das letzte Objekt im Text (Modelle schreiben die Antwort ans Ende). Eine bloße Liste wird zu
/// `{"liste": […]}`. `None`, wenn nichts Lesbares darin steht.
pub fn json_finden(inhalt: &str) -> Option<Value> {
    let ohne = denktext_entfernen(inhalt);
    let t = ohne.trim();
    // Schritt 8 · A: Ein Komma vor `}` oder `]` (häufig bei kleinen Modellen) macht sonst das
    // ganze Objekt unlesbar. Gültiges JSON hat dort nie ein Komma – es wegzulassen ändert nichts.
    json_in(&ohne_schlusskomma(t))
}

/// Entfernt Kommas direkt vor `}` oder `]` außerhalb von Zeichenketten.
fn ohne_schlusskomma(t: &str) -> String {
    let zeichen: Vec<char> = t.chars().collect();
    let mut aus = String::with_capacity(t.len());
    let mut in_text = false;
    let mut maskiert = false;
    for (i, &c) in zeichen.iter().enumerate() {
        if in_text {
            match c {
                _ if maskiert => maskiert = false,
                '\\' => maskiert = true,
                '"' => in_text = false,
                _ => {}
            }
        } else if c == '"' {
            in_text = true;
        } else if c == ','
            && matches!(
                zeichen[i + 1..].iter().find(|x| !x.is_whitespace()),
                Some('}') | Some(']')
            )
        {
            continue;
        }
        aus.push(c);
    }
    aus
}

fn json_in(t: &str) -> Option<Value> {
    let als_objekt = |w: Value| match w {
        Value::Object(_) => Some(w),
        Value::Array(_) => Some(json!({ "liste": w })),
        _ => None,
    };
    if let Ok(w) = serde_json::from_str::<Value>(t)
        && let Some(o) = als_objekt(w)
    {
        return Some(o);
    }
    // Codeblock ```json … ``` irgendwo im Text.
    if let Some(start) = t.find("```") {
        let nach = &t[start + 3..];
        let nach = nach.strip_prefix("json").unwrap_or(nach);
        if let Some(ende) = nach.find("```")
            && let Ok(w) = serde_json::from_str::<Value>(nach[..ende].trim())
            && let Some(o) = als_objekt(w)
        {
            return Some(o);
        }
    }
    let alle = kandidaten(t);
    alle.iter()
        .rev()
        .find(|w| w.is_object())
        .cloned()
        .or_else(|| alle.into_iter().rev().find_map(als_objekt))
}

/// Eine Nummer aus der Antwort: `3`, `"3"`, `"#3"`, `"Nr. 3"`, `3.0`.
pub fn nummer(wert: &Value) -> Option<usize> {
    match wert {
        Value::Number(n) => n
            .as_u64()
            .or_else(|| {
                n.as_f64()
                    .filter(|f| f.fract() == 0.0 && *f >= 0.0)
                    .map(|f| f as u64)
            })
            .map(|z| z as usize),
        Value::String(s) => {
            let ziffern: String = s
                .trim()
                .trim_start_matches(|c: char| !c.is_ascii_digit())
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            ziffern.parse().ok()
        }
        _ => None,
    }
}

/// Sicherheit in Prozent, großzügig gelesen: `90`, `"90"`, `"90 %"`, `0.9` (Anteil), `90.0`.
/// Werte über 100 oder Unlesbares: `None`.
pub fn sicherheit(wert: &Value) -> Option<u8> {
    let zahl = match wert {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) => s
            .trim()
            .trim_end_matches('%')
            .trim()
            .replace(',', ".")
            .parse::<f64>()
            .ok()?,
        _ => return None,
    };
    let prozent = if zahl > 0.0 && zahl < 1.0 || (zahl == 1.0 && wert.is_f64()) {
        zahl * 100.0
    } else {
        zahl
    };
    (0.0..=100.0)
        .contains(&prozent)
        .then(|| prozent.round() as u8)
}

// ── Schritt 10 · I: der Ausweg „unsicher“ ───────────────────────────────────

/// Sagt die Antwort ausdrücklich, dass das Modell unsicher ist (`"unsicher": true`, auch als
/// Text „ja“/„true“)? Jeder Prompt der Bibliothek bietet diesen Ausweg an, damit ein Modell
/// nicht raten muss.
pub fn unsicher(wert: &Value) -> bool {
    match wert.get("unsicher") {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => matches!(s.trim().to_lowercase().as_str(), "true" | "ja"),
        _ => false,
    }
}

/// „unsicher“ heißt für jede Stelle, die eine Sicherheit liest: Sicherheit 0. Gilt für das Objekt
/// selbst und für Objekte in seinen Listen (z. B. die Einträge von `ergebnisse`).
pub fn unsicher_anwenden(mut wert: Value) -> Value {
    fn anwenden(wert: &mut Value, tiefe: u8) {
        if unsicher(wert)
            && let Some(objekt) = wert.as_object_mut()
        {
            objekt.insert("sicherheit".into(), Value::from(0));
        }
        if tiefe == 0 {
            return;
        }
        if let Some(objekt) = wert.as_object_mut() {
            for liste in objekt.values_mut().filter(|w| w.is_array()) {
                for eintrag in liste.as_array_mut().into_iter().flatten() {
                    anwenden(eintrag, tiefe - 1);
                }
            }
        }
    }
    anwenden(&mut wert, 1);
    wert
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denktext_wird_ueberlesen() {
        assert_eq!(
            denktext_entfernen("<think>Hmm, REWE ist ein Supermarkt.</think>\n{\"a\":1}").trim(),
            "{\"a\":1}"
        );
        assert_eq!(denktext_entfernen("nur ende</think>{}").trim(), "{}");
        assert_eq!(denktext_entfernen("{} <think>abgeschnitten").trim(), "{}");
        assert_eq!(
            denktext_entfernen("<think>a</think>x<think>b</think>y"),
            "xy"
        );
    }

    #[test]
    fn json_mit_saetzen_codeblock_und_liste() {
        let ziel = json!({"ergebnisse": [{"nr": 1}]});
        for antwort in [
            r#"{"ergebnisse":[{"nr":1}]}"#,
            "<think>Ich überlege {nicht json} …</think>\nHier ist das Ergebnis:\n{\"ergebnisse\":[{\"nr\":1}]}\nIch hoffe, das hilft.",
            "```json\n{\"ergebnisse\":[{\"nr\":1}]}\n```",
            "Antwort: ```\n{\"ergebnisse\":[{\"nr\":1}]}\n``` fertig",
            "Beispiel {\"x\": \"}\"} und dann {\"ergebnisse\":[{\"nr\":1}]}",
        ] {
            assert_eq!(json_finden(antwort), Some(ziel.clone()), "{antwort}");
        }
        assert_eq!(
            json_finden(r#"[{"nr":1}]"#),
            Some(json!({"liste": [{"nr": 1}]}))
        );
        assert_eq!(json_finden("Ich weiß es nicht."), None);
        assert_eq!(json_finden(""), None);
        assert_eq!(json_finden("{kaputt"), None);
        // Komma am Ende (auch im Codeblock); Kommas in Texten bleiben.
        assert_eq!(
            json_finden("Hier:\n```json\n{\"a\": [1, 2,], \"b\": \"x,}\",}\n```"),
            Some(json!({"a": [1, 2], "b": "x,}"}))
        );
    }

    #[test]
    fn nummern_und_sicherheit_grosszuegig() {
        assert_eq!(nummer(&json!(3)), Some(3));
        assert_eq!(nummer(&json!("3")), Some(3));
        assert_eq!(nummer(&json!("Nr. 12")), Some(12));
        assert_eq!(nummer(&json!("#4")), Some(4));
        assert_eq!(nummer(&json!(2.0)), Some(2));
        assert_eq!(nummer(&json!("x")), None);
        assert_eq!(sicherheit(&json!(90)), Some(90));
        assert_eq!(sicherheit(&json!("85 %")), Some(85));
        assert_eq!(sicherheit(&json!(0.9)), Some(90));
        assert_eq!(sicherheit(&json!(1.0)), Some(100));
        assert_eq!(sicherheit(&json!(1)), Some(1));
        assert_eq!(sicherheit(&json!(101)), None);
        assert_eq!(sicherheit(&json!("hoch")), None);
    }

    #[test]
    fn unsicher_setzt_die_sicherheit_auf_null() {
        use serde_json::json;
        assert!(unsicher(&json!({"unsicher": true})));
        assert!(unsicher(&json!({"unsicher": "ja"})));
        assert!(!unsicher(&json!({"unsicher": false})));
        assert!(!unsicher(&json!({"art": "rechnung"})));
        assert_eq!(
            unsicher_anwenden(json!({"art": "rechnung", "sicherheit": 90, "unsicher": true}))["sicherheit"],
            0
        );
        let v = unsicher_anwenden(json!({"ergebnisse": [
            {"nr": 1, "kategorie": "k1", "sicherheit": 80},
            {"nr": 2, "kategorie": "k2", "sicherheit": 80, "unsicher": true}
        ]}));
        assert_eq!(v["ergebnisse"][0]["sicherheit"], 80);
        assert_eq!(v["ergebnisse"][1]["sicherheit"], 0);
        // Ohne das Feld bleibt alles, wie es ist.
        let gleich = json!({"art": "rechnung", "sicherheit": 90});
        assert_eq!(unsicher_anwenden(gleich.clone()), gleich);
    }
}
