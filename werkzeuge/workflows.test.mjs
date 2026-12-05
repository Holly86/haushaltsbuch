// Tests für die GitHub-Workflows: Wo darf der private Signaturschlüssel stehen, sind fremde Actions
// fest eingebunden?  Aufruf: node --test werkzeuge/*.test.mjs
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import test from 'node:test';

const ORDNER = new URL('../.github/workflows/', import.meta.url);
const workflows = readdirSync(ORDNER)
  .filter((name) => name.endsWith('.yml'))
  .map((name) => [name, readFileSync(new URL(name, ORDNER), 'utf8')]);

/** Schritte eines Workflows als Textblöcke (jede Zeile ab „      - “ beginnt einen neuen Schritt). */
function schritte(text) {
  const bloecke = [];
  for (const zeile of text.split(/\r?\n/)) {
    if (/^ {6}- /.test(zeile)) bloecke.push([]);
    bloecke.at(-1)?.push(zeile);
  }
  return bloecke.map((zeilen) => zeilen.join('\n'));
}

test('Der Signaturschlüssel steht nur im Schritt „Signieren“, und der installiert nichts', () => {
  const [, text] = workflows.find(([name]) => name === 'veroeffentlichen.yml');
  const mitSchluessel = schritte(text).filter((schritt) => schritt.includes('TAURI_SIGNING_PRIVATE_KEY'));
  assert.equal(mitSchluessel.length, 1, 'genau ein Schritt mit dem Schlüssel');
  const [schritt] = mitSchluessel;
  assert.match(schritt, /- name: Signieren\n/);
  assert.match(schritt, /signer sign --app-version/);
  assert.doesNotMatch(schritt, /npm (?:ci|install|run)|cargo |uses:/);
  // Kein anderes Secret außerhalb dieses Schritts, auch nicht auf Job- oder Workflow-Ebene.
  const ohneSchritt = text.replace(schritt, '');
  assert.doesNotMatch(ohneSchritt, /secrets\./);
});

test('npm ci läuft im Release-Workflow ohne Installationsskripte und ohne Zwischenspeicher', () => {
  const [, text] = workflows.find(([name]) => name === 'veroeffentlichen.yml');
  const aufrufe = text.match(/npm ci[^\n]*/g) ?? [];
  assert.ok(aufrufe.length >= 2);
  for (const aufruf of aufrufe) assert.match(aufruf, /--ignore-scripts/);
  assert.doesNotMatch(text, /rust-cache|cache: npm/);
});

test('Rechte je Job, Release nur als Entwurf', () => {
  const [, text] = workflows.find(([name]) => name === 'veroeffentlichen.yml');
  assert.match(text, /^permissions: \{\}$/m);
  assert.equal((text.match(/contents: write/g) ?? []).length, 1);
  assert.match(text, /gh release create [^\n]*--draft/);
  assert.match(text, /isDraft/);
});

test('Fremde Actions sind auf eine vollständige Commit-SHA festgelegt', () => {
  for (const [name, text] of workflows) {
    for (const [, aktion] of text.matchAll(/uses:\s*(\S+)/g)) {
      assert.match(aktion, /^[\w.-]+\/[\w.-]+@[0-9a-f]{40}$/, `${name}: ${aktion}`);
    }
  }
});
