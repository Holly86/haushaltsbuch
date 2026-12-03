//! Review 3 · Befund 9: Eine Anrede im ganzen Programm – „Sie“ (docs/ENTSCHEIDUNGEN.md).
//!
//! Durchsucht die Texte von Kern, Programmfenster und Oberfläche (samt Vorschau und Hilfe) nach
//! Du- und Ihr-Anreden. Ausgenommen sind nur die Anweisungen an das KI-Modell (Prompts: „Du
//! hilfst einem privaten Haushaltsbuch …“) – sie sprechen das Modell an, nicht den Menschen.

use std::fs;
use std::path::{Path, PathBuf};

/// Wörter, die nur in einer Du- oder Ihr-Anrede vorkommen (ganze Wörter, Groß/klein wie hier).
const WOERTER: &[&str] = &[
    "du",
    "Du",
    "dein",
    "Dein",
    "deine",
    "Deine",
    "deinen",
    "Deinen",
    "deinem",
    "Deinem",
    "deiner",
    "Deiner",
    "deines",
    "Deines",
    "dich",
    "Dich",
    "euch",
    "Euch",
    "eure",
    "Eure",
    "euren",
    "eurem",
    "eurer",
    "möchtest",
    "kannst",
    "willst",
    "musst",
    "brauchst",
    "solltest",
    "hast",
    "bist",
    "probiere",
    "Probiere",
    "wähle",
    "Wähle",
    "klicke",
    "Klicke",
    "habt",
    "könnt",
    "wollt",
];

/// Wortfolgen einer Ihr-Anrede („überweisen tut ihr selbst“). Einzelnes „ihr“ ist meist „ihr
/// Beleg“ (Besitz) und bleibt erlaubt.
const FOLGEN: &[&str] = &[
    "ihr selbst",
    "tut ihr",
    "habt ihr",
    "könnt ihr",
    "wollt ihr",
    "seid ihr",
];

/// Anweisungen an das KI-Modell (Prompts) – erlaubt.
const PROMPT: &[&str] = &[
    "Du hilfst",
    "Du bekommst",
    "Du liest",
    "führst du",
    "von dir",
    "deine Sicherheit",
];

fn dateien(ordner: &Path, liste: &mut Vec<PathBuf>) {
    let Ok(eintraege) = fs::read_dir(ordner) else {
        return;
    };
    for e in eintraege.flatten() {
        let p = e.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if p.is_dir() {
            if name != "node_modules" && name != "target" {
                dateien(&p, liste);
            }
        } else if [".rs", ".ts", ".tsx"].iter().any(|x| name.ends_with(x)) {
            liste.push(p);
        }
    }
}

fn ist_prompt(pfad: &Path, zeile: &str) -> bool {
    let p = pfad.to_string_lossy().replace('\\', "/");
    p.contains("/src/ki/") || p.ends_with("/src/ki.rs") || PROMPT.iter().any(|x| zeile.contains(x))
}

/// Fundstellen einer Du-/Ihr-Anrede in einem Text (für den Test und seine Selbstprüfung).
fn anreden(zeile: &str) -> Vec<String> {
    let mut funde: Vec<String> = zeile
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|w| WOERTER.contains(w))
        .map(str::to_string)
        .collect();
    funde.extend(
        FOLGEN
            .iter()
            .filter(|f| zeile.contains(*f))
            .map(|f| f.to_string()),
    );
    funde
}

#[test]
fn erkennt_du_und_ihr_anreden() {
    assert_eq!(anreden("Was möchtest du wissen?"), ["möchtest", "du"]);
    assert_eq!(
        anreden("überweisen tut ihr selbst"),
        ["ihr selbst", "tut ihr"]
    );
    assert!(anreden("Was möchten Sie wissen? Das Foto ist jetzt ihr Beleg.").is_empty());
    assert!(anreden("let dir = tempfile::tempdir().unwrap();").is_empty());
}

#[test]
fn ueberall_die_anrede_sie() {
    let wurzel = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut liste = Vec::new();
    for ordner in ["crates/kern/src", "app/src-tauri/src", "app/src"] {
        dateien(&wurzel.join(ordner), &mut liste);
    }
    assert!(liste.len() > 100, "Quelltexte nicht gefunden");
    let mut fehler = Vec::new();
    for pfad in &liste {
        let text = fs::read_to_string(pfad).unwrap_or_default();
        for (nr, zeile) in text.lines().enumerate() {
            if ist_prompt(pfad, zeile) {
                continue;
            }
            let funde = anreden(zeile);
            if !funde.is_empty() {
                fehler.push(format!(
                    "{}:{}: {} – {}",
                    pfad.strip_prefix(&wurzel).unwrap_or(pfad).display(),
                    nr + 1,
                    funde.join(", "),
                    zeile.trim()
                ));
            }
        }
    }
    assert!(
        fehler.is_empty(),
        "Bitte „Sie“ statt „du/ihr“ (Befund 9):\n{}",
        fehler.join("\n")
    );
}
