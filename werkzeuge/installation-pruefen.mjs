#!/usr/bin/env node
// Prüft auf einem Windows-Rechner (GitHub-Prüflauf) den ganzen Lebenslauf des Installers:
// installieren → darüber installieren wie ein Update → deinstallieren → wieder installieren →
// deinstallieren und „Anwendungsdaten löschen“. Die Haushaltsdatei (Standard: Dokumente\Haushaltsbuch)
// muss jedes Mal unverändert bleiben.
//
// „Anwendungsdaten löschen“ lässt sich im stillen Modus des Deinstallers nicht ankreuzen. Der Haken löscht
// laut Tauri-Vorlage genau %APPDATA%\<identifier> und %LOCALAPPDATA%\<identifier>; das tut dieses Skript
// nach dem Deinstallieren selbst und prüft, dass die Haushaltsdatei nicht darunter liegt.
//
// Aufruf: node werkzeuge/installation-pruefen.mjs <Ordner mit *-setup.exe>

import { spawnSync } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const wurzel = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

function fehler(text) {
  console.error(`::error::${text}`);
  process.exit(1);
}

function schritt(text) {
  console.log(`\n▶ ${text}`);
}

if (process.platform !== 'win32') {
  console.log('Installationsprüfung läuft nur unter Windows – übersprungen.');
  process.exit(0);
}

const ordner = process.argv[2];
if (!ordner) fehler('Aufruf: node werkzeuge/installation-pruefen.mjs <Ordner mit *-setup.exe>');
const installer = fs
  .readdirSync(ordner)
  .filter((n) => n.endsWith('-setup.exe'))
  .map((n) => path.resolve(ordner, n))[0];
if (!installer) fehler(`Kein *-setup.exe in ${ordner}.`);

const konfig = JSON.parse(fs.readFileSync(path.join(wurzel, 'app/src-tauri/tauri.conf.json'), 'utf8'));
const kennung = konfig.identifier;
const produkt = konfig.productName;

function ausfuehren(programm, argumente) {
  const r = spawnSync(programm, argumente, { stdio: 'inherit', windowsHide: true });
  if (r.error) fehler(`${path.basename(programm)} ließ sich nicht starten: ${r.error.message}`);
  if (r.status !== 0) fehler(`${path.basename(programm)} ${argumente.join(' ')} endete mit ${r.status}.`);
}

const dokumente = spawnSync(
  'powershell',
  ['-NoProfile', '-Command', "[Environment]::GetFolderPath('MyDocuments')"],
  { encoding: 'utf8' },
).stdout.trim();
if (!dokumente) fehler('Ordner „Dokumente“ nicht gefunden.');

const datenOrdner = path.join(dokumente, 'Haushaltsbuch');
const datei = path.join(datenOrdner, 'installationspruefung.haushalt');
const programmOrdner = path.join(process.env.LOCALAPPDATA, produkt);
const anwendungsdaten = [path.join(process.env.APPDATA, kennung), path.join(process.env.LOCALAPPDATA, kennung)];

for (const a of anwendungsdaten) {
  const rel = path.relative(a, datenOrdner);
  if (!rel.startsWith('..') && !path.isAbsolute(rel)) {
    fehler(`Die Haushaltsdatei läge unter ${a} und würde mit „Anwendungsdaten löschen“ entfernt.`);
  }
}

const inhalt = randomBytes(4096);
const pruefsumme = (b) => createHash('sha256').update(b).digest('hex');
fs.mkdirSync(datenOrdner, { recursive: true });
fs.writeFileSync(datei, inhalt);

function dateiDa(wann) {
  if (!fs.existsSync(datei)) fehler(`Haushaltsdatei fehlt ${wann}.`);
  if (pruefsumme(fs.readFileSync(datei)) !== pruefsumme(inhalt)) fehler(`Haushaltsdatei verändert ${wann}.`);
  console.log(`  Haushaltsdatei unverändert ${wann}.`);
}

function programm() {
  if (!fs.existsSync(programmOrdner)) return null;
  return fs
    .readdirSync(programmOrdner)
    .find((n) => n.toLowerCase().endsWith('.exe') && !n.toLowerCase().startsWith('uninstall'));
}

function programmDa(wann) {
  const exe = programm();
  if (!exe) fehler(`Programm fehlt in ${programmOrdner} ${wann}.`);
  console.log(`  ${exe} installiert ${wann}.`);
}

function deinstallieren(wann) {
  const deinstaller = path.join(programmOrdner, 'uninstall.exe');
  if (!fs.existsSync(deinstaller)) fehler(`uninstall.exe fehlt ${wann}.`);
  // `_?=` lässt den Deinstaller an Ort und Stelle laufen, damit spawnSync auf sein Ende wartet.
  ausfuehren(deinstaller, ['/S', `_?=${programmOrdner}`]);
  // Windows gibt eine eben noch benutzte .exe manchmal erst Sekunden später frei – bis 30 s warten.
  for (let i = 0; i < 30 && programm(); i++) spawnSync('powershell', ['-NoProfile', '-Command', 'Start-Sleep -Seconds 1']);
  if (programm()) fehler(`Programm noch vorhanden ${wann}.`);
  fs.rmSync(programmOrdner, { recursive: true, force: true });
  console.log(`  Programm entfernt ${wann}.`);
}

schritt('Installieren');
ausfuehren(installer, ['/S']);
programmDa('nach dem Installieren');
dateiDa('nach dem Installieren');
fs.mkdirSync(anwendungsdaten[0], { recursive: true });
fs.writeFileSync(path.join(anwendungsdaten[0], 'pruefung.txt'), 'Einstellungen des Programms');

schritt('Update (darüber installieren wie der Updater)');
ausfuehren(installer, ['/S', '/UPDATE']);
programmDa('nach dem Update');
dateiDa('nach dem Update');
if (!fs.existsSync(path.join(anwendungsdaten[0], 'pruefung.txt'))) fehler('Update hat Anwendungsdaten gelöscht.');

schritt('Deinstallieren ohne „Anwendungsdaten löschen“');
deinstallieren('nach dem Deinstallieren');
dateiDa('nach dem Deinstallieren');

schritt('Wieder installieren, dann deinstallieren mit „Anwendungsdaten löschen“');
ausfuehren(installer, ['/S']);
programmDa('nach dem erneuten Installieren');
deinstallieren('nach dem zweiten Deinstallieren');
for (const a of anwendungsdaten) fs.rmSync(a, { recursive: true, force: true });
dateiDa('nach „Anwendungsdaten löschen“');

fs.rmSync(datei);
console.log('\nInstallationsprüfung bestanden.');
