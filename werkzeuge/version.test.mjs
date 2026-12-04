// Tests für werkzeuge/version.mjs.  Aufruf: node --test werkzeuge/
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import {
  PLATZHALTER_SCHLUESSEL,
  cargoVersion,
  latestJson,
  neuesterAbschnitt,
  pruefen,
  setzen,
} from './version.mjs';

const CARGO = `[workspace]\nmembers = ["a"]\n\n[workspace.package]\nversion = "0.8.0"\nedition = "2024"\n\n[profile.release]\nlto = true\n`;
const TAURI = (version, pubkey = 'RWQ-erfunden') =>
  `{\n  "productName": "X",\n  "version": "${version}",\n  "bundle": { "targets": ["nsis"] },\n  "plugins": { "updater": { "pubkey": "${pubkey}", "endpoints": ["https://example.invalid/latest.json"] } }\n}\n`;
const PACKAGE = (version) => `{\n  "name": "x",\n  "version": "${version}",\n  "dependencies": { "y": "1.0.0" }\n}\n`;
const LOCK = (a, b = a) =>
  `{\n  "name": "x",\n  "version": "${a}",\n  "packages": {\n    "": { "name": "x", "version": "${b}" },\n    "node_modules/y": { "version": "1.0.0" }\n  }\n}\n`;

const gleich = { cargo: CARGO, tauri: TAURI('0.8.0'), package: PACKAGE('0.8.0'), packageLock: LOCK('0.8.0') };

test('liest die Version aus [workspace.package]', () => {
  assert.equal(cargoVersion(CARGO), '0.8.0');
  assert.throws(() => cargoVersion('[package]\nversion = "1.0.0"\n'));
});

test('gleiche Versionen sind in Ordnung, abweichende werden genannt', () => {
  assert.deepEqual(pruefen(gleich), []);
  const fehler = pruefen({ ...gleich, package: PACKAGE('0.0.0'), packageLock: LOCK('0.8.0', '0.7.9') });
  assert.equal(fehler.length, 2);
  assert.match(fehler[0], /app\/package\.json: „0\.0\.0“ statt „0\.8\.0“/);
  assert.match(fehler[1], /packages\.""/);
});

test('Tag muss v + Version sein', () => {
  assert.deepEqual(pruefen(gleich, { tag: 'v0.8.0' }), []);
  assert.match(pruefen(gleich, { tag: 'v0.8.1' })[0], /passt nicht/);
  assert.match(pruefen(gleich, { tag: '0.8.0' })[0], /passt nicht/);
});

test('Veröffentlichen verlangt einen eingetragenen öffentlichen Schlüssel', () => {
  assert.deepEqual(pruefen(gleich, { veroeffentlichen: true }), []);
  const ohne = { ...gleich, tauri: TAURI('0.8.0', `${PLATZHALTER_SCHLUESSEL} – siehe Anleitung`) };
  assert.match(pruefen(ohne, { veroeffentlichen: true })[0], /Platzhalter/);
});

test('setzen ändert nur die Versionen und lässt Abhängigkeiten und Formatierung stehen', () => {
  const neu = setzen(gleich, '0.8.1');
  assert.deepEqual(pruefen(neu), []);
  assert.equal(cargoVersion(neu.cargo), '0.8.1');
  assert.ok(neu.cargo.includes('lto = true'));
  assert.equal(neu.tauri, TAURI('0.8.1'));
  assert.equal(neu.package, PACKAGE('0.8.1'));
  assert.ok(neu.packageLock.includes('"node_modules/y": { "version": "1.0.0" }'));
  assert.throws(() => setzen(gleich, '0.8'));
});

test('das Repository selbst hat überall dieselbe Version', () => {
  const lesen = (p) => readFileSync(new URL(`../${p}`, import.meta.url), 'utf8');
  const fehler = pruefen({
    cargo: lesen('Cargo.toml'),
    tauri: lesen('app/src-tauri/tauri.conf.json'),
    package: lesen('app/package.json'),
    packageLock: lesen('app/package-lock.json'),
  });
  assert.deepEqual(fehler, []);
});

test('Release-Text ist der oberste Abschnitt von WAS-IST-NEU', () => {
  const text = '# Was ist neu\n\nEinleitung\n\n## Version 0.8.1\n- eins\n- zwei\n  weiter\n\n## Schritt 7\n- alt\n';
  assert.equal(neuesterAbschnitt(text), '## Version 0.8.1\n- eins\n- zwei\n  weiter\n');
  assert.equal(neuesterAbschnitt('## Nur einer\n- a\n'), '## Nur einer\n- a\n');
  assert.throws(() => neuesterAbschnitt('# Ohne Abschnitte\n'));
});

test('latest.json im Format des Tauri-Updaters', () => {
  const json = latestJson({
    version: '0.8.1',
    notizen: '## Version 0.8.1\n- eins\n',
    datum: '2026-12-04T10:00:00Z',
    repo: 'beispiel/haushaltsbuch',
    tag: 'v0.8.1',
    installer: 'Haushaltsbuch_0.8.1_x64-setup.exe',
    signatur: 'erfundene-signatur\n',
  });
  assert.equal(json.version, '0.8.1');
  assert.equal(json.pub_date, '2026-12-04T10:00:00Z');
  const eintrag = json.platforms['windows-x86_64'];
  assert.deepEqual(json.platforms['windows-x86_64-nsis'], eintrag);
  assert.equal(eintrag.signature, 'erfundene-signatur');
  assert.equal(
    eintrag.url,
    'https://github.com/beispiel/haushaltsbuch/releases/download/v0.8.1/Haushaltsbuch_0.8.1_x64-setup.exe',
  );
});
