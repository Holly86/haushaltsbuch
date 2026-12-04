#!/usr/bin/env node
// Versionsnummer des Programms. Sie steht an einer Stelle – `version` in `[workspace.package]` der
// Cargo.toml im Hauptordner – und wird in zwei Dateien gespiegelt, weil die Werkzeuge sie dort lesen:
//   - app/src-tauri/tauri.conf.json  (Installer und Updater)
//   - app/package.json, app/package-lock.json  (Oberfläche)
//
// Aufruf:
//   node werkzeuge/version.mjs                     → zeigt die Version
//   node werkzeuge/version.mjs pruefen             → Fehler, wenn die Dateien nicht übereinstimmen
//   node werkzeuge/version.mjs pruefen --tag v0.8.0  → zusätzlich: passt der Git-Tag?
//   node werkzeuge/version.mjs pruefen --veroeffentlichen → zusätzlich: Updater-Schlüssel eingetragen?
//   node werkzeuge/version.mjs setzen 0.8.1        → trägt die neue Version überall ein
//   node werkzeuge/version.mjs neuigkeiten         → oberster Abschnitt von docs/WAS-IST-NEU.md (Release-Text)
//   node werkzeuge/version.mjs latest-json <tag> <installer.exe> <repo>  → latest.json für den Updater
//
// Die Funktionen sind ausgelagert, damit `version.test.mjs` sie ohne Dateien prüfen kann.

import { readFileSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const WURZEL = join(dirname(fileURLToPath(import.meta.url)), '..');
const pfad = (...teile) => join(WURZEL, ...teile);

/** Platzhalter in tauri.conf.json, solange kein öffentlicher Schlüssel eingetragen ist. */
export const PLATZHALTER_SCHLUESSEL = 'OEFFENTLICHER-SCHLUESSEL-FEHLT';

const SEMVER = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/;

/** Version aus dem Abschnitt `[workspace.package]` einer Cargo.toml. */
export function cargoVersion(text) {
  const abschnitt = text.split(/^\[/m).find((teil) => teil.startsWith('workspace.package]'));
  const treffer = abschnitt?.match(/^version\s*=\s*"([^"]+)"/m);
  if (!treffer) throw new Error('In Cargo.toml fehlt `version` unter [workspace.package].');
  return treffer[1];
}

/** Setzt die Version im Abschnitt `[workspace.package]`; der Rest der Datei bleibt, wie er ist. */
export function cargoVersionSetzen(text, version) {
  return text.replace(/(\[workspace\.package\][^[]*?^version\s*=\s*")[^"]+(")/m, `$1${version}$2`);
}

/** Alle Fundstellen der Version: [Datei, gefundene Version]. */
export function fundstellen(dateien) {
  const lock = JSON.parse(dateien.packageLock);
  return [
    ['Cargo.toml', cargoVersion(dateien.cargo)],
    ['app/src-tauri/tauri.conf.json', JSON.parse(dateien.tauri).version],
    ['app/package.json', JSON.parse(dateien.package).version],
    ['app/package-lock.json', lock.version],
    ['app/package-lock.json (packages."")', lock.packages?.['']?.version],
  ];
}

/** Liest alle Dateien, die eine Version tragen. */
function dateienLesen() {
  return {
    cargo: readFileSync(pfad('Cargo.toml'), 'utf8'),
    tauri: readFileSync(pfad('app/src-tauri/tauri.conf.json'), 'utf8'),
    package: readFileSync(pfad('app/package.json'), 'utf8'),
    packageLock: readFileSync(pfad('app/package-lock.json'), 'utf8'),
  };
}

/** Fehlertexte; leer heißt: alles in Ordnung. */
export function pruefen(dateien, { tag = null, veroeffentlichen = false } = {}) {
  const fehler = [];
  const liste = fundstellen(dateien);
  const [, soll] = liste[0];
  if (!SEMVER.test(soll)) fehler.push(`Cargo.toml: „${soll}“ ist keine Versionsnummer wie 0.8.0.`);
  for (const [datei, ist] of liste.slice(1)) {
    if (ist !== soll) fehler.push(`${datei}: „${ist ?? 'fehlt'}“ statt „${soll}“ (wie in Cargo.toml).`);
  }
  if (tag !== null && tag !== `v${soll}`) {
    fehler.push(`Der Tag „${tag}“ passt nicht zur Version „${soll}“ – erwartet wird „v${soll}“.`);
  }
  if (veroeffentlichen) {
    const updater = JSON.parse(dateien.tauri).plugins?.updater;
    const schluessel = updater?.pubkey ?? '';
    if (schluessel === '' || schluessel.includes(PLATZHALTER_SCHLUESSEL)) {
      fehler.push(
        'app/src-tauri/tauri.conf.json: plugins.updater.pubkey ist noch der Platzhalter. ' +
          'Öffentlichen Schlüssel eintragen (siehe docs/ENTWICKLUNG.md, „Updates veröffentlichen“).',
      );
    }
    if (!(updater?.endpoints ?? []).length) fehler.push('app/src-tauri/tauri.conf.json: plugins.updater.endpoints fehlt.');
  }
  return fehler;
}

/**
 * Ersetzt die ersten `anzahl` Einträge `"version": "…"` (in diesen Dateien die oberste Ebene bzw. im
 * package-lock zusätzlich `packages.""`). Die übrige Formatierung bleibt unverändert.
 */
function jsonVersionSetzen(text, version, anzahl) {
  let rest = anzahl;
  return text.replace(/("version"\s*:\s*")[^"]*(")/g, (ganz, vorne, hinten) => {
    if (rest <= 0) return ganz;
    rest -= 1;
    return `${vorne}${version}${hinten}`;
  });
}

/** Trägt `version` in allen Dateien ein und gibt die neuen Inhalte zurück. */
export function setzen(dateien, version) {
  if (!SEMVER.test(version)) throw new Error(`„${version}“ ist keine Versionsnummer wie 0.8.1.`);
  const neu = {
    cargo: cargoVersionSetzen(dateien.cargo, version),
    tauri: jsonVersionSetzen(dateien.tauri, version, 1),
    package: jsonVersionSetzen(dateien.package, version, 1),
    packageLock: jsonVersionSetzen(dateien.packageLock, version, 2),
  };
  const fehler = pruefen(neu);
  if (fehler.length) throw new Error(`Version ließ sich nicht überall eintragen:\n${fehler.join('\n')}`);
  return neu;
}

/**
 * Oberster Abschnitt von docs/WAS-IST-NEU.md: Überschrift `## …` und ihre Punkte, ohne die Einleitung
 * davor und ohne die älteren Abschnitte. So steht derselbe Text im Release und im Programm.
 */
export function neuesterAbschnitt(text) {
  const zeilen = text.split(/\r?\n/);
  const start = zeilen.findIndex((z) => z.startsWith('## '));
  if (start < 0) throw new Error('docs/WAS-IST-NEU.md hat keinen Abschnitt „## …“.');
  const rest = zeilen.slice(start + 1);
  const ende = rest.findIndex((z) => z.startsWith('## '));
  const abschnitt = [zeilen[start], ...(ende < 0 ? rest : rest.slice(0, ende))];
  while (abschnitt.length && abschnitt[abschnitt.length - 1].trim() === '') abschnitt.pop();
  return `${abschnitt.join('\n')}\n`;
}

/**
 * latest.json für den Tauri-Updater (statisches Format). Zwei Schlüssel für Windows: mit Paketart
 * (`windows-x86_64-nsis`, von neueren Updatern zuerst gesucht) und ohne.
 */
export function latestJson({ version, notizen, datum, repo, tag, installer, signatur }) {
  const url = `https://github.com/${repo}/releases/download/${encodeURIComponent(tag)}/${encodeURIComponent(installer)}`;
  const eintrag = { signature: signatur.trim(), url };
  return {
    version,
    notes: notizen,
    pub_date: datum,
    platforms: {
      'windows-x86_64-nsis': eintrag,
      'windows-x86_64': eintrag,
    },
  };
}

function hauptprogramm(argumente) {
  const [befehl = 'zeigen', ...rest] = argumente;
  const dateien = dateienLesen();
  const version = cargoVersion(dateien.cargo);
  if (befehl === 'zeigen') {
    console.log(version);
    return 0;
  }
  if (befehl === 'pruefen') {
    const tagStelle = rest.indexOf('--tag');
    const tag = tagStelle >= 0 ? rest[tagStelle + 1] ?? '' : null;
    const fehler = pruefen(dateien, { tag, veroeffentlichen: rest.includes('--veroeffentlichen') });
    if (fehler.length) {
      console.error('Versionsprüfung:\n' + fehler.map((f) => `  ${f}`).join('\n'));
      if (fehler.some((f) => f.includes('statt'))) {
        console.error('\nKorrigieren mit:  node werkzeuge/version.mjs setzen <version>');
      }
      return 1;
    }
    console.log(`Versionsprüfung: überall ${version}${tag ? `, Tag ${tag}` : ''}.`);
    return 0;
  }
  if (befehl === 'setzen') {
    const neu = setzen(dateien, rest[0] ?? '');
    writeFileSync(pfad('Cargo.toml'), neu.cargo);
    writeFileSync(pfad('app/src-tauri/tauri.conf.json'), neu.tauri);
    writeFileSync(pfad('app/package.json'), neu.package);
    writeFileSync(pfad('app/package-lock.json'), neu.packageLock);
    console.log(`Version ${rest[0]} eingetragen. Cargo.lock aktualisiert der nächste cargo-Lauf (z. B. cargo check).`);
    return 0;
  }
  if (befehl === 'neuigkeiten') {
    process.stdout.write(neuesterAbschnitt(readFileSync(pfad('docs/WAS-IST-NEU.md'), 'utf8')));
    return 0;
  }
  if (befehl === 'latest-json') {
    const [tag, installerPfad, repo] = rest;
    if (!tag || !installerPfad || !repo) throw new Error('Aufruf: latest-json <tag> <installer.exe> <besitzer/repo>');
    const json = latestJson({
      version,
      notizen: neuesterAbschnitt(readFileSync(pfad('docs/WAS-IST-NEU.md'), 'utf8')),
      datum: new Date().toISOString().replace(/\.\d{3}Z$/, 'Z'),
      repo,
      tag,
      installer: basename(installerPfad),
      signatur: readFileSync(`${installerPfad}.sig`, 'utf8'),
    });
    process.stdout.write(`${JSON.stringify(json, null, 2)}\n`);
    return 0;
  }
  console.error(`Unbekannter Befehl „${befehl}“. Möglich: zeigen, pruefen, setzen, neuigkeiten, latest-json.`);
  return 2;
}

// Nur als Programm ausführen, nicht beim Einbinden in den Test (Windows: Groß-/Kleinschreibung egal).
const gleicherPfad = (a, b) => (process.platform === 'win32' ? a.toLowerCase() === b.toLowerCase() : a === b);
if (process.argv[1] && gleicherPfad(resolve(process.argv[1]), fileURLToPath(import.meta.url))) {
  process.exitCode = hauptprogramm(process.argv.slice(2));
}
