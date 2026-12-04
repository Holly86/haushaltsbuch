// Tests für den Commit-Prüfer (werkzeuge/geheimnis-pruefung.mjs).  Aufruf: node --test werkzeuge/
// Alle Namen, Nummern und „Schlüssel“ hier sind erfunden. Schlüsselartige Texte werden erst zur
// Laufzeit zusammengesetzt, damit der Prüfer diese Datei selbst nicht anmahnt.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import {
  eintraegeLesen,
  ibanGueltig,
  namePruefen,
  textPruefen,
  wortlistenLaden,
  wortMuster,
} from './geheimnis-pruefung.mjs';

const liste = (eintraege, quelle = 'Test') => [{ quelle, eintraege, muster: eintraege.map(wortMuster) }];
const leererOrdner = () => mkdtempSync(join(tmpdir(), 'hhb-pruefer-'));

test('Einträge: je Zeile einer, Kommentare und Leerzeilen zählen nicht', () => {
  assert.deepEqual(eintraegeLesen('# Kopf\nErika Beispiel\n\n  Musterweg 5   # Anschrift\n'), ['Erika Beispiel', 'Musterweg 5']);
  assert.deepEqual(eintraegeLesen('Erika; Beispielstadt ;', /;/), ['Erika', 'Beispielstadt']);
});

test('ein Eintrag passt als ganzes Wort, Groß/klein egal', () => {
  const m = wortMuster('Erika');
  assert.ok(m.test('Gehalt für ERIKA im November'));
  assert.ok(m.test('erika.beispiel'));
  assert.ok(!m.test('Amerikaner'), 'nicht mitten im Wort');
  assert.ok(!m.test('Erikas'), 'nicht als Wortanfang ohne *');
});

test('Umlaute passen auch umschrieben, Leerzeichen auch mehrfach', () => {
  const m = wortMuster('Jörg Müßig');
  assert.ok(m.test('Jörg Müßig'));
  assert.ok(m.test('JOERG   MUESSIG'));
  assert.ok(m.test('joerg müssig'));
  assert.ok(!m.test('Jorg Mussig'));
});

test('* steht für beliebige Buchstaben', () => {
  const m = wortMuster('Beispiel*');
  assert.ok(m.test('Beispielweg 3'));
  assert.ok(m.test('beispiel'));
  assert.ok(!m.test('Zumbeispiel'));
  const zahl = wortMuster('4711*');
  assert.ok(zahl.test('Kunde 471199'));
});

test('Sonderzeichen im Eintrag werden wörtlich genommen', () => {
  const m = wortMuster('Beispiel-Werke (Nord)');
  assert.ok(m.test('Lastschrift Beispiel-Werke (Nord) GmbH'));
  assert.ok(!m.test('Beispiel Werke Nord'));
});

test('Funde nennen Ort und Nummer, nie das private Wort', () => {
  const funde = textPruefen('a.ts', 'erste Zeile\nÜberweisung an Erika Beispiel\n', liste(['Musterweg', 'Erika Beispiel'], '~/.haushaltsbuch-privat.txt'));
  assert.deepEqual(funde, ['a.ts:2  Eintrag Nr. 2 aus ~/.haushaltsbuch-privat.txt']);
  assert.ok(!funde.join().includes('Erika'));
});

test('Dateinamen werden auch geprüft', () => {
  assert.deepEqual(namePruefen('docs/brief_an_erika.md', liste(['Erika'])), ['docs/brief_an_erika.md  Dateiname: Eintrag Nr. 1 aus Test']);
  assert.deepEqual(namePruefen('docs/brief.md', liste(['Erika'])), []);
});

test('Schlüssel und Tokens werden erkannt', () => {
  const s = (...teile) => teile.join('');
  const beispiele = [
    s('sk-', 'proj-', 'A'.repeat(24)),
    s('gh', 'p_', 'B'.repeat(36)),
    s('-----BEGIN ', 'PRIVATE KEY-----'),
    s('untrusted comment: ', 'rsign', ' encrypted secret key'),
    // Base64-Form, wie `npx tauri signer generate` den privaten Schlüssel ausgibt
    Buffer.from(s('untrusted comment: ', 'rsign', ' encrypted secret key\nRWRT')).toString('base64'),
    Buffer.from(s('untrusted comment: ', 'minisign', ' encrypted secret key\nRWRT')).toString('base64'),
  ];
  for (const b of beispiele) assert.equal(textPruefen('x', b, []).length, 1, b);
  // Der öffentliche Schlüssel darf ins Repository (tauri.conf.json).
  const oeffentlich = Buffer.from(s('untrusted comment: ', 'minisign public key: 1234\nRWQ')).toString('base64');
  assert.deepEqual(textPruefen('x', oeffentlich, []), []);
});

test('nur gültige IBANs werden angemahnt', () => {
  assert.ok(ibanGueltig(['DE89', '3704 0044 0532 0130 00'].join(' ')), 'bekannte Beispiel-IBAN mit stimmender Prüfziffer');
  assert.ok(!ibanGueltig('DE00 1234 5678 9012 3456 78'));
  assert.equal(textPruefen('x', 'IBAN DE00 1234 5678 9012 3456 78', []).length, 0);
});

test('Wortlisten: Umgebungsvariable (Datei oder Wörter), Heimordner und alter Ort gelten zusammen', () => {
  const heim = leererOrdner();
  const repo = leererOrdner();
  writeFileSync(join(heim, '.haushaltsbuch-privat.txt'), '# privat\nErika\n');
  writeFileSync(join(repo, '.geheim-liste.txt'), 'Musterweg\n');
  const datei = join(leererOrdner(), 'worte.txt');
  writeFileSync(datei, 'Beispielstadt\n');

  const mitDatei = wortlistenLaden({ umgebung: { HHB_PRIVAT_WORTE: datei }, heim, repo });
  assert.deepEqual(
    mitDatei.map((l) => [l.quelle.split(' ')[0], l.eintraege]),
    [
      ['HHB_PRIVAT_WORTE', ['Beispielstadt']],
      ['~/.haushaltsbuch-privat.txt', ['Erika']],
      ['.geheim-liste.txt', ['Musterweg']],
    ],
  );
  const mitWorten = wortlistenLaden({ umgebung: { HHB_PRIVAT_WORTE: 'Anna; Ben' }, heim: leererOrdner(), repo: leererOrdner() });
  assert.deepEqual(mitWorten[0].eintraege, ['Anna', 'Ben']);
  assert.deepEqual(wortlistenLaden({ umgebung: {}, heim: leererOrdner(), repo: leererOrdner() }), []);
});

test('als Hook: ein Commit-Text mit privatem Wort wird abgelehnt', () => {
  const skript = fileURLToPath(new URL('./geheimnis-pruefung.mjs', import.meta.url));
  const nachricht = join(leererOrdner(), 'COMMIT_EDITMSG');
  const umgebung = { ...process.env, HHB_PRIVAT_WORTE: 'Erika', HOME: leererOrdner(), USERPROFILE: leererOrdner() };
  writeFileSync(nachricht, 'Buchung für Erika korrigiert\n# Erika in einer Kommentarzeile zählt nicht\n');
  assert.throws(() => execFileSync('node', [skript, '--nachricht', nachricht], { env: umgebung, stdio: 'pipe' }));
  writeFileSync(nachricht, 'Buchung korrigiert\n# Erika in einer Kommentarzeile zählt nicht\n');
  const ausgabe = execFileSync('node', [skript, '--nachricht', nachricht], { env: umgebung, encoding: 'utf8' });
  assert.match(ausgabe, /Commit-Text in Ordnung, 1 private Wörter geprüft/);
});
