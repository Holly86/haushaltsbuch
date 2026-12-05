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
  signaturPruefen,
  signiererPaket,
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

// Mit einem Wegwerf-Schlüssel erzeugt (`tauri signer generate`, dann `tauri signer sign --app-version
// 0.8.1`); der private Teil ist gelöscht. Öffentlicher Schlüssel und Signatur sind nicht geheim.
const TEST_PUBKEY =
  'dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEEyMTNGNDkzNDBEOTE4RTEKUldUaEdObEFrL1FUb3BsWkZRbDVBbzYyaHFqN1N1Z1Vob2Qrdi9jSTNUTTBjV0FMdjdkMzFPem8K';
const TEST_SIG =
  'dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVUaEdObEFrL1FUb2p0UWJLa0pJd0dGellFZDhYTXFYNE05RmswbnF2djJ3ckpRdElCYnNBWGJ6Wkc2SmFMYnloM0RwdXRQTmpITy8xdDh2cStCMmU3NlIyQWxQam1ITUFNPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk2NDY4ODY3CWZpbGU6SGF1c2hhbHRzYnVjaF8wLjguMV94NjQtc2V0dXAuZXhlCXZlcnNpb246MC44LjEKSW80YzdhT2l3dk53dzhDQ3RrUE92U2JCbkEyMmRYR0M5RHJUdDRQMHZHViszVEsxamsvZklkSHpVUVU0QnRWMUlBVW96N1ArYitrR0l0MmZPMndhRGc9PQo=';
const TEST_INHALT = Buffer.from('Erfundener Installer nur fuer den Test\n');
const TEST_DATEI = 'Haushaltsbuch_0.8.1_x64-setup.exe';

test('Signaturprüfung: passende Signatur aus `tauri signer sign` wird angenommen', () => {
  assert.deepEqual(
    signaturPruefen({ pubkey: TEST_PUBKEY, signatur: TEST_SIG, inhalt: TEST_INHALT, datei: TEST_DATEI, version: '0.8.1' }),
    [],
  );
});

test('Signaturprüfung: veränderte Datei, andere Version, anderer Name werden genannt', () => {
  const fehler = signaturPruefen({
    pubkey: TEST_PUBKEY,
    signatur: TEST_SIG,
    inhalt: Buffer.from('Erfundener Installer nur fuer den Test!\n'),
    datei: 'Haushaltsbuch_0.8.2_x64-setup.exe',
    version: '0.8.2',
  });
  assert.equal(fehler.length, 3);
  assert.match(fehler[0], /passt nicht zum Inhalt/);
  assert.match(fehler[1], /Datei/);
  assert.match(fehler[2], /Version „0\.8\.1“ statt „0\.8\.2“/);
});

test('Signaturprüfung: Schlüssel aus tauri.conf.json passt nicht zur Wegwerf-Signatur', () => {
  const pubkey = JSON.parse(readFileSync(new URL('../app/src-tauri/tauri.conf.json', import.meta.url), 'utf8')).plugins
    .updater.pubkey;
  const fehler = signaturPruefen({ pubkey, signatur: TEST_SIG, inhalt: TEST_INHALT });
  assert.deepEqual(fehler, ['Die Signatur stammt von einem anderen Schlüssel als dem öffentlichen in tauri.conf.json.']);
});

test('Signaturprüfung: unbrauchbare Eingaben ergeben einen Fehlertext statt einer Ausnahme', () => {
  assert.equal(signaturPruefen({ pubkey: 'kaputt', signatur: TEST_SIG, inhalt: TEST_INHALT }).length, 1);
  assert.equal(signaturPruefen({ pubkey: TEST_PUBKEY, signatur: 'kaputt', inhalt: TEST_INHALT }).length, 1);
});

test('Signier-Paket enthält nur die Tauri-CLI aus app/package-lock.json, mit Prüfsummen', () => {
  const lockText = readFileSync(new URL('../app/package-lock.json', import.meta.url), 'utf8');
  const lock = JSON.parse(lockText);
  const { packageJson, packageLock } = signiererPaket(lockText);
  const cli = lock.packages['node_modules/@tauri-apps/cli'];
  assert.deepEqual(packageJson.dependencies, { '@tauri-apps/cli': cli.version });
  const orte = Object.keys(packageLock.packages).filter((ort) => ort !== '');
  assert.ok(orte.length >= 2);
  for (const ort of orte) {
    assert.match(ort, /^node_modules\/@tauri-apps\/cli(?:-|$)/);
    assert.equal(packageLock.packages[ort].integrity, lock.packages[ort].integrity);
    assert.equal(packageLock.packages[ort].dev, undefined);
  }
  assert.throws(() => signiererPaket('{"packages":{}}'), /@tauri-apps\/cli/);
});
