#!/usr/bin/env node
// Prüft Dateien auf Dinge, die nie ins Repository gehören:
//   - gültige IBANs (Prüfziffer stimmt → könnte echt sein),
//   - Schlüssel und Zugangsdaten (API-Schlüssel, private Schlüssel, Tokens),
//   - Wörter aus der lokalen Sperrliste `.geheim-liste.txt` (echte Namen usw., wird nie eingecheckt).
//
// Aufruf:  node werkzeuge/geheimnis-pruefung.mjs           → vorgemerkte Dateien (git add)
//          node werkzeuge/geheimnis-pruefung.mjs --alle    → alle Dateien im Repository
//
// Erfundene IBANs in Tests/Beispielen bitte mit falscher Prüfziffer schreiben, z. B. „DE00 1234 5678 9012 3456 78“.

import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';

const alle = process.argv.includes('--alle');
const git = (...args) => execFileSync('git', args, { encoding: 'buffer', maxBuffer: 256 * 1024 * 1024 });

const dateien = (alle
  ? git('ls-files', '-z')
  : git('diff', '--cached', '--name-only', '--diff-filter=ACMR', '-z')
).toString('utf8').split('\0').filter(Boolean);

const AUSNAHMEN = [/^LICENSE$/, /package-lock\.json$/, /Cargo\.lock$/, /\.(png|jpe?g|ico|woff2?|ttf|zip|hhb)$/i];

const MUSTER = [
  ['API-Schlüssel (OpenAI o. ä.)', /\bsk-(?:proj-)?[A-Za-z0-9_-]{20,}/],
  ['GitHub-Token', /\b(?:ghp|gho|ghu|ghs)_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{30,}/],
  ['Privater Schlüssel', /-----BEGIN (?:RSA |EC |OPENSSH |DSA )?PRIVATE KEY-----/],
  ['AWS-Schlüssel', /\bAKIA[0-9A-Z]{16}\b/],
  ['Slack-Token', /\bxox[abprs]-[A-Za-z0-9-]{10,}/],
  ['Anthropic-Schlüssel', /\bsk-ant-[A-Za-z0-9_-]{20,}/],
];

function ibanGueltig(roh) {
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

const sperrliste = existsSync('.geheim-liste.txt')
  ? readFileSync('.geheim-liste.txt', 'utf8').split(/\r?\n/).map((z) => z.trim()).filter((z) => z && !z.startsWith('#'))
  : [];

const funde = [];
for (const datei of dateien) {
  if (AUSNAHMEN.some((m) => m.test(datei))) continue;
  let inhalt;
  try {
    inhalt = alle ? readFileSync(datei) : git('show', `:${datei}`);
  } catch {
    continue;
  }
  if (inhalt.includes(0)) continue; // Binärdatei
  const text = inhalt.toString('utf8');
  const zeilen = text.split('\n');
  zeilen.forEach((zeile, i) => {
    const ort = `${datei}:${i + 1}`;
    for (const [name, muster] of MUSTER) if (muster.test(zeile)) funde.push(`${ort}  ${name}`);
    for (const treffer of zeile.matchAll(IBAN)) {
      if (ibanGueltig(treffer[0])) funde.push(`${ort}  gültige IBAN „${treffer[0].slice(0, 6)}…“ – erfundene IBANs mit falscher Prüfziffer schreiben`);
    }
    const klein = zeile.toLowerCase();
    for (const wort of sperrliste) {
      if (klein.includes(wort.toLowerCase())) funde.push(`${ort}  Eintrag aus .geheim-liste.txt`);
    }
  });
}

if (funde.length) {
  console.error('Geheimnis-Prüfung: Diese Stellen gehören nicht ins Repository:\n');
  for (const f of funde) console.error('  ' + f);
  console.error('\nBitte entfernen oder durch erfundene Daten ersetzen. (Nur im Notfall: git commit --no-verify)');
  process.exit(1);
}
console.log(`Geheimnis-Prüfung: ${dateien.length} Datei(en) in Ordnung.`);
