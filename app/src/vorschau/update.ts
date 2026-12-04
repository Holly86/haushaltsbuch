// Vorschau-Antworten von Schritt 8 · R (Updates) für den Browser. Es wird nichts geladen oder installiert.
// Die laufende Version kommt aus den Beispieldaten (vom Kern erzeugt); die gefundene Version und ihre
// Neuigkeiten sind erfunden und werden über die Adresse gewählt:
//   &update=neu                 Version 0.8.1 ist verfügbar
//   &update=aktuell             (Standard) keine neuere Version
//   &update=fehler              GitHub nicht erreichbar
//   &update=nicht-eingerichtet  selbst gebaut, ohne Signaturschlüssel
//   &update=sicherung-fehlt     Version 0.8.1 verfügbar, aber das Sichern vor dem Update scheitert

import type { NotfallAnsicht } from '../vertrag/notfall';
import type { UpdateAnsicht, UpdateBefehle } from '../vertrag/update';
import { fehler, vorschauOffen, vorschauZustand, type TeilAntworten } from '../vorschau';

const NEUE_VERSION = '0.8.1';
const HINWEIS =
  'Vor dem Update wird die Haushaltsdatei gesichert (ins gewählte Sicherungsziel, sonst in den Ordner „Sicherungen vor Updates“ neben der Datei). Danach schließt das Programm, installiert die neue Version und startet neu. Die Haushaltsdatei bleibt, wo sie ist.';

function szenario(): string {
  return new URLSearchParams(window.location.search).get('update') ?? 'aktuell';
}

let gesucht = false;

async function ansicht(): Promise<UpdateAnsicht> {
  const { daten } = await vorschauZustand();
  const version = (daten['notfall'] as NotfallAnsicht | undefined)?.version.programm ?? 'Version 0.8.0';
  const basis: UpdateAnsicht = {
    version,
    stand: 'nicht_gesucht',
    text: 'Noch nicht nach Updates gesucht.',
    kurz: 'Noch nicht gesucht',
    neue_version: null,
    veroeffentlicht: null,
    neuigkeiten: [],
    gesucht: null,
    hinweis: HINWEIS,
    eingerichtet: true,
    laeuft: false,
  };
  const art = szenario();
  if (art === 'nicht-eingerichtet') {
    return {
      ...basis,
      stand: 'nicht_eingerichtet',
      eingerichtet: false,
      kurz: 'Nicht eingerichtet',
      text: 'In dieser Fassung sind Updates nicht eingerichtet (selbst gebaut, ohne Signaturschlüssel). Neue Versionen gibt es auf der GitHub-Seite des Projekts.',
    };
  }
  if (!gesucht) return basis;
  const zuletzt = { ...basis, gesucht: 'Zuletzt gesucht: 30.11.2026, 09:12' };
  if (art === 'neu' || art === 'sicherung-fehlt') {
    return {
      ...zuletzt,
      stand: 'neu',
      text: `Version ${NEUE_VERSION} verfügbar`,
      kurz: `Update auf ${NEUE_VERSION} verfügbar`,
      neue_version: NEUE_VERSION,
      veroeffentlicht: 'Veröffentlicht am 28.11.2026',
      neuigkeiten: [
        {
          titel: `Version ${NEUE_VERSION} · Kleinigkeiten`,
          punkte: [
            'Buchungen lassen sich nach Schlagwort filtern.',
            'Die Vorschau zeigt Engpässe am Wochenende schon am Freitag.',
            'Die Hilfe erklärt, wie Updates und Sicherungen zusammenspielen.',
          ],
        },
      ],
    };
  }
  if (art === 'fehler') {
    return {
      ...zuletzt,
      stand: 'fehler',
      text: 'GitHub ist gerade nicht erreichbar. Bitte die Internetverbindung prüfen und später noch einmal versuchen.',
      kurz: 'Suche fehlgeschlagen',
    };
  }
  return {
    ...zuletzt,
    stand: 'aktuell',
    text: 'Sie haben die neueste Version.',
    kurz: 'Sie haben die neueste Version',
  };
}

export const antworten: TeilAntworten<UpdateBefehle> = {
  async update_ansicht() {
    return ansicht();
  },

  async update_pruefen(args) {
    if (args.beimStart) {
      if (gesucht) return ansicht();
      await vorschauOffen();
    }
    gesucht = true;
    return ansicht();
  },

  async update_installieren() {
    const jetzt = await ansicht();
    if (jetzt.stand !== 'neu') {
      throw fehler('ungueltig', 'Es ist kein Update gefunden. Bitte zuerst „Nach Updates suchen“.');
    }
    if (szenario() === 'sicherung-fehlt') {
      throw fehler(
        'ungueltig',
        'Vor dem Update ließ sich die Haushaltsdatei nicht sichern: Der Sicherungsordner ist nicht erreichbar. Das Update wurde nicht installiert.',
      );
    }
    return `Vorschau: Hier würde jetzt die Haushaltsdatei gesichert, Version ${NEUE_VERSION} geladen, ihre Signatur geprüft und installiert. Es wurde nichts verändert.`;
  },
};
