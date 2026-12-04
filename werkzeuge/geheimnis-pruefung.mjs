#!/usr/bin/env node
// Prüft Dateien und Commit-Texte auf Dinge, die nie ins Repository gehören:
//   - gültige IBANs (Prüfziffer stimmt → könnte echt sein),
//   - Schlüssel und Zugangsdaten (API-Schlüssel, private Schlüssel, Tokens, Signaturschlüssel des Updaters),
//   - Wörter aus einer privaten Wortliste (echte Namen, Straßen, Arbeitgeber, Händler aus den eigenen
//     Kontoauszügen …). Die Liste liegt AUSSERHALB des Repositorys, damit sie nie mit eingecheckt wird:
//       1. Umgebungsvariable HHB_PRIVAT_WORTE: Pfad zu einer Datei – oder die Wörter selbst, mit „;“ getrennt
//       2. ~/.haushaltsbuch-privat.txt (Windows: %USERPROFILE%\.haushaltsbuch-privat.txt)
//       3. .geheim-liste.txt im Repository (älterer Ort, per .gitignore ausgeschlossen)
//     Alle vorhandenen Quellen gelten zusammen. Aufbau: je Zeile ein Eintrag, „#“ leitet einen Kommentar ein.
//     Ein Eintrag passt als ganzes Wort, ohne Rücksicht auf Groß-/Kleinschreibung; „ä“ passt auch auf „ae“
//     usw., Leerzeichen auch auf mehrere. „*“ steht für beliebige Buchstaben („Muster*“ passt auf „Musterweg“).
//
// Aufruf:  node werkzeuge/geheimnis-pruefung.mjs                  → vorgemerkte Dateien (git add)
//          node werkzeuge/geheimnis-pruefung.mjs --alle           → alle Dateien im Repository
//          node werkzeuge/geheimnis-pruefung.mjs --nachricht <datei>  → Commit-Text (Hook commit-msg)
//          node werkzeuge/geheimnis-pruefung.mjs --liste          → zeigt, welche Wortlisten gelesen werden
//
// Gefundene Wörter werden nicht ausgegeben, nur ihre Nummer in der Liste – die Ausgabe darf jeder sehen.
// Erfundene IBANs in Tests/Beispielen bitte mit falscher Prüfziffer schreiben, z. B. „DE00 1234 5678 9012 3456 78“.

import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const AUSNAHMEN = [/^LICENSE$/, /package-lock\.json$/, /Cargo\.lock$/, /\.(png|jpe?g|ico|woff2?|ttf|zip|hhb)$/i];

// Die Muster sind so geschrieben, dass sie nicht auf diese Datei selbst passen ([d], [ ] …).
export const MUSTER = [
  ['API-Schlüssel (OpenAI o. ä.)', /\bsk-(?:proj-)?[A-Za-z0-9_-]{20,}/],
  ['GitHub-Token', /\b(?:ghp|gho|ghu|ghs)_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{30,}/],
  ['Privater Schlüssel', /-----BEGIN (?:RSA |EC |OPENSSH |DSA |ENCRYPTED )?PRIVATE KEY-----/],
  ['AWS-Schlüssel', /\bAKIA[0-9A-Z]{16}\b/],
  ['Slack-Token', /\bxox[abprs]-[A-Za-z0-9-]{10,}/],
  ['Anthropic-Schlüssel', /\bsk-ant-[A-Za-z0-9_-]{20,}/],
  // Signaturschlüssel des Updaters (minisign/rsign): Klartext und die Base64-Form aus `tauri signer generate`.
  ['Privater Signaturschlüssel (Updater)', /(?:rsign|minisign)[ ](?:encrypted[ ])?secret[ ]key/i],
  [
    'Privater Signaturschlüssel (Updater, Base64)',
    /[d]W50cnVzdGVkIGNvbW1lbnQ6IHJzaWdu|[d]W50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduI(?:GVuY3J5cHRlZCBzZWNyZXQ|HNlY3JldCBrZXk)/,
  ],
];

export function ibanGueltig(roh) {
  const iban = roh.replace(/\s+/g, '').toUpperCase();
  if (iban.length < 15 || iban.length > 34) return false;
  const umgestellt = iban.slice(4) + iban.slice(0, 4);
  let rest = 0;
  for (const z of umgestellt) {
    const wert = /[0-9]/.test(z) ? z : String(z.charCodeAt(0) - 55);
    for (const ziffer of wert) rest = (rest * 10 + Number(ziffer)) % 97;
  }
  return rest === 1;
}
const IBAN = /\b[A-Z]{2}\d{2}(?: ?[A-Z0-9]{4}){2,7}(?: ?[A-Z0-9]{1,4})?\b/g;

// ── Private Wortliste ─────────────────────────────────────────────────────────────────────────

/** Einträge aus dem Text einer Wortliste (je Zeile einer; „#“ = Kommentar; leere Zeilen zählen nicht). */
export function eintraegeLesen(text, trenner = /\r?\n/) {
  return text
    .split(trenner)
    .map((z) => z.replace(/(^|\s)#.*$/, '').trim())
    .filter((z) => z.length > 0);
}

const UMLAUTE = { ä: '(?:ä|ae)', ö: '(?:ö|oe)', ü: '(?:ü|ue)', ß: '(?:ß|ss)' };

/** Regulärer Ausdruck für einen Eintrag: ganzes Wort, Groß/klein egal, Umlaute auch umschrieben. */
export function wortMuster(eintrag) {
  let quelle = '';
  for (const zeichen of eintrag.toLowerCase()) {
    if (zeichen === '*') quelle += '[\\p{L}\\p{N}]*';
    else if (/\s/.test(zeichen)) quelle += quelle.endsWith('\\s+') ? '' : '\\s+';
    else if (UMLAUTE[zeichen]) quelle += UMLAUTE[zeichen];
    else quelle += zeichen.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  }
  return new RegExp(`(?<![\\p{L}\\p{N}])${quelle}(?![\\p{L}\\p{N}])`, 'iu');
}

/**
 * Alle Wortlisten, die gelten. `umgebung`, `heim` und `repo` sind Parameter, damit der Test eigene
 * Orte vorgeben kann. Ergebnis: [{ quelle, eintraege }].
 */
export function wortlistenLaden({ umgebung = process.env, heim = homedir(), repo = process.cwd() } = {}) {
  const listen = [];
  const variable = umgebung.HHB_PRIVAT_WORTE?.trim();
  if (variable) {
    if (existsSync(variable)) {
      listen.push({ quelle: `HHB_PRIVAT_WORTE (${variable})`, eintraege: eintraegeLesen(readFileSync(variable, 'utf8')) });
    } else {
      listen.push({ quelle: 'HHB_PRIVAT_WORTE', eintraege: eintraegeLesen(variable, /;|\r?\n/) });
    }
  }
  const privat = join(heim, '.haushaltsbuch-privat.txt');
  if (existsSync(privat)) {
    listen.push({ quelle: '~/.haushaltsbuch-privat.txt', eintraege: eintraegeLesen(readFileSync(privat, 'utf8')) });
  }
  const alt = join(repo, '.geheim-liste.txt');
  if (existsSync(alt)) {
    listen.push({ quelle: '.geheim-liste.txt', eintraege: eintraegeLesen(readFileSync(alt, 'utf8')) });
  }
  return listen.map((l) => ({ ...l, muster: l.eintraege.map(wortMuster) }));
}

/**
 * Prüft einen Text. `ort` wird jedem Fund vorangestellt (Datei oder „Commit-Text“).
 * Ergebnis: Liste lesbarer Funde, ohne das gefundene private Wort selbst.
 */
export function textPruefen(ort, text, wortlisten) {
  const funde = [];
  text.split('\n').forEach((zeile, i) => {
    const stelle = `${ort}:${i + 1}`;
    for (const [name, muster] of MUSTER) if (muster.test(zeile)) funde.push(`${stelle}  ${name}`);
    for (const treffer of zeile.matchAll(IBAN)) {
      if (ibanGueltig(treffer[0])) {
        funde.push(`${stelle}  gültige IBAN „${treffer[0].slice(0, 6)}…“ – erfundene IBANs mit falscher Prüfziffer schreiben`);
      }
    }
    for (const liste of wortlisten) {
      liste.muster.forEach((muster, nr) => {
        if (muster.test(zeile)) funde.push(`${stelle}  Eintrag Nr. ${nr + 1} aus ${liste.quelle}`);
      });
    }
  });
  return funde;
}

/** Auch Datei- und Ordnernamen dürfen kein privates Wort enthalten. */
export function namePruefen(datei, wortlisten) {
  const funde = [];
  for (const liste of wortlisten) {
    liste.muster.forEach((muster, nr) => {
      if (muster.test(datei.replace(/[/_.-]+/g, ' '))) funde.push(`${datei}  Dateiname: Eintrag Nr. ${nr + 1} aus ${liste.quelle}`);
    });
  }
  return funde;
}

function hauptprogramm(argumente) {
  const git = (...args) => execFileSync('git', args, { encoding: 'buffer', maxBuffer: 256 * 1024 * 1024 });
  const wortlisten = wortlistenLaden();

  if (argumente.includes('--liste')) {
    if (wortlisten.length === 0) {
      console.log('Keine private Wortliste gefunden (HHB_PRIVAT_WORTE, ~/.haushaltsbuch-privat.txt, .geheim-liste.txt).');
    }
    for (const l of wortlisten) console.log(`${l.quelle}: ${l.eintraege.length} Einträge`);
    return 0;
  }

  const funde = [];
  const nachricht = argumente.indexOf('--nachricht');
  let anzahl = 0;
  if (nachricht >= 0) {
    const text = readFileSync(argumente[nachricht + 1], 'utf8')
      .split('\n')
      .filter((z) => !z.startsWith('#'))
      .join('\n');
    funde.push(...textPruefen('Commit-Text', text, wortlisten));
    anzahl = 1;
  } else {
    const alle = argumente.includes('--alle');
    const dateien = (alle
      ? git('ls-files', '-z')
      : git('diff', '--cached', '--name-only', '--diff-filter=ACMR', '-z')
    )
      .toString('utf8')
      .split('\0')
      .filter(Boolean);
    anzahl = dateien.length;
    for (const datei of dateien) {
      funde.push(...namePruefen(datei, wortlisten));
      if (AUSNAHMEN.some((m) => m.test(datei))) continue;
      let inhalt;
      try {
        inhalt = alle ? readFileSync(datei) : git('show', `:${datei}`);
      } catch {
        continue;
      }
      if (inhalt.includes(0)) continue; // Binärdatei
      funde.push(...textPruefen(datei, inhalt.toString('utf8'), wortlisten));
    }
  }

  if (funde.length) {
    console.error('Geheimnis-Prüfung: Diese Stellen gehören nicht ins Repository:\n');
    for (const f of funde) console.error('  ' + f);
    console.error('\nBitte entfernen oder durch erfundene Daten ersetzen. (Nur im Notfall: git commit --no-verify)');
    return 1;
  }
  const listen = wortlisten.length ? `, ${wortlisten.reduce((s, l) => s + l.eintraege.length, 0)} private Wörter geprüft` : '';
  console.log(
    nachricht >= 0
      ? `Geheimnis-Prüfung: Commit-Text in Ordnung${listen}.`
      : `Geheimnis-Prüfung: ${anzahl} Datei(en) in Ordnung${listen}.`,
  );
  return 0;
}

// Nur als Programm ausführen, nicht beim Einbinden in den Test (Windows: Groß-/Kleinschreibung egal).
const gleicherPfad = (a, b) => (process.platform === 'win32' ? a.toLowerCase() === b.toLowerCase() : a === b);
if (process.argv[1] && gleicherPfad(resolve(process.argv[1]), fileURLToPath(import.meta.url))) {
  process.exitCode = hauptprogramm(process.argv.slice(2));
}
