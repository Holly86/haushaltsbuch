// V6 · Hilfe: kurze Fragen und Antworten in aufklappbaren Abschnitten. Nur Text, keine Zahlen
// aus dem Haushalt. Sprünge führen an den Ort, um den es geht.
import type { ReactNode } from 'react';
import '../einstellungen/einstellungen.css';
import { springen, type SprungZiel } from '../springen';
import { Abschnitt } from '../teile/Abschnitt';

interface Frage {
  frage: string;
  antwort: ReactNode;
  /** Sprung an den Ort, um den es geht. */
  ziel?: { text: string; sprung: SprungZiel };
}

interface Thema {
  kennung: string;
  titel: string;
  kurz: string;
  fragen: Frage[];
}

const THEMEN: Thema[] = [
  {
    kennung: 'bedienung',
    titel: 'Bedienung',
    kurz: 'Seitenleiste, Abschnitte, Dialoge, „?“ und „→“',
    fragen: [
      {
        frage: 'Wie finde ich mich zurecht?',
        antwort:
          'Links steht die Seitenleiste mit den Gruppen Überblick, Geld, Plan, Verträge, Besitz, Steuern und System. Ein Klick auf eine Gruppe klappt sie auf; darunter stehen ihre Seiten. Oben in der Kopfleiste stehen Suche, „+ Neu“ und das Haushaltsmenü.',
      },
      {
        frage: 'Wo fange ich an?',
        antwort:
          'Auf Start. Dort steht alles, was Aufmerksamkeit braucht, in einer Liste „Zu erledigen“. Ein Vorgang hat überall denselben Stand – was hier erledigt ist, ist es auch anderswo.',
        ziel: { text: 'Zu Start →', sprung: { seite: 'start', reiter: null, id: null } },
      },
      {
        frage: 'Was bedeuten ▸, „?“ und „→“?',
        antwort:
          '▸ vor einer Überschrift klappt einen Abschnitt auf oder zu; zugeklappt zeigt er eine Kurzzeile mit dem Stand. „?“ neben einer Beschriftung öffnet eine kurze Erklärung. „→“ auf einem Knopf springt an den Ort, an dem man die Sache erledigt.',
      },
      {
        frage: 'Wie ändere ich etwas?',
        antwort:
          'Zeile anklicken oder „Ändern“ wählen: Bearbeiten, Anlegen und Einstellungen öffnen sich in einem Fenster in der Mitte. Der rote Knopf unten rechts speichert, „Abbrechen“ oder Esc schließt ohne zu speichern. Die Liste bleibt dahinter stehen.',
      },
      {
        frage: 'Wie sehe ich, wie eine Zahl entsteht?',
        antwort:
          'Eine Kennzahl lässt sich anklicken. Dann zeigt der Rechenweg jeden Posten, aus dem sie sich zusammensetzt. Dieselbe Zahl steht überall gleich da, weil sie nur an einer Stelle gerechnet wird.',
      },
      {
        frage: 'Wo stelle ich Farben und Schriftgröße ein?',
        antwort:
          'Im Haushaltsmenü oben rechts unter „Darstellung“. Die Wahl gilt nur auf diesem PC; die Haushaltsdatei bleibt unverändert.',
      },
    ],
  },
  {
    kennung: 'daten',
    titel: 'Daten und Sicherheit',
    kurz: 'Wo die Daten liegen, woher sie kommen, Sicherung, KI',
    fragen: [
      {
        frage: 'Wo liegen meine Daten?',
        antwort:
          'In einer einzigen, mit Ihrer Passphrase verschlüsselten Haushaltsdatei auf diesem PC oder einem Laufwerk Ihrer Wahl. Ohne Passphrase ist sie nicht lesbar – auch für niemanden sonst.',
        ziel: {
          text: 'Zu Daten und Sicherung →',
          sprung: { seite: 'einstellungen', reiter: 'daten-und-sicherung', id: null },
        },
      },
      {
        frage: 'Wie kommen Umsätze ins Programm?',
        antwort:
          'Über Kontoauszüge (PDF) und Exporte aus Bank oder Finanz-App (CSV, camt, Excel – z. B. aus Finanzguru oder finanzblick) im Eingang, über den beobachteten Ordner, Paperless oder von Hand über „+ Neu“. Einen direkten Abruf bei der Bank gibt es bewusst nicht. Den Stand eines Kontos belegt der Kontoauszug.',
        ziel: { text: 'Zum Eingang →', sprung: { seite: 'eingang', reiter: null, id: null } },
      },
      {
        frage: 'Wie sichere ich den Haushalt?',
        antwort:
          'Unter System › Daten und Sicherung ein Ziel wählen (USB-Stick oder Netzlaufwerk) und „Jetzt sichern“. Automatisch sichern lässt sich dort auch einstellen. „Sicherung prüfen“ zeigt, ob sich eine Sicherung wirklich zurückholen lässt.',
      },
      {
        frage: 'Löst das Programm Zahlungen aus?',
        antwort:
          'Nein. Es liest Kontostände und Umsätze, schlägt vor und formuliert Schreiben. Zahlungen, Kündigungen und Steuerabgaben macht immer der Mensch selbst.',
      },
      {
        frage: 'Was bekommt die KI zu sehen?',
        antwort:
          'Nur, wenn Sie die KI einschalten. Vorher werden Namen, IBANs und weitere eigene Angaben auf diesem PC durch Platzhalter ersetzt und nachgeprüft. Die KI rechnet keine Beträge; ohne KI funktioniert alles Rechnen weiter.',
        ziel: { text: 'Zu KI und Automatik →', sprung: { seite: 'ki', reiter: 'automatik-und-datenschutz', id: null } },
      },
      {
        frage: 'Wo trage ich Zugänge ein (KI, Paperless, Ordner)?',
        antwort:
          'Unter System › Anbindungen. Schlüssel und Token liegen nur verschlüsselt in Ihrer Haushaltsdatei und werden nirgends angezeigt.',
        ziel: { text: 'Zu Anbindungen →', sprung: { seite: 'ki', reiter: 'anbindungen', id: null } },
      },
    ],
  },
  {
    kennung: 'vorlaeufig',
    titel: 'Was heißt „vorläufig“?',
    kurz: 'Warum manche Zahlen ein „vorläufig“ tragen',
    fragen: [
      {
        frage: 'Warum steht bei einer Zahl „vorläufig“?',
        antwort:
          'Weil ein Nachweis fehlt – zum Beispiel ist der Kontoauszug eines Kontos noch nicht da oder ein Kurs ist veraltet. Die Zahl ist dann so gut, wie es die vorhandenen Daten erlauben. Das Programm zeigt lieber eine Lücke als eine erfundene Zahl.',
      },
      {
        frage: 'Wie wird eine Zahl wieder endgültig?',
        antwort:
          'Indem der fehlende Nachweis kommt. Einen Kontostand belegt nur der Kontoauszug der Bank (mit stimmender Saldenprobe) – Exporte und zugeordnete Kategorien zählen mit, belegen ihn aber nicht. Bei anderen Zahlen fehlt etwa ein Kurs oder ein Beleg. Warum genau, steht bei der Zahl und hinter „1 Konto vorläufig“ oben; was zu tun ist, in „Zu erledigen“ auf Start.',
        ziel: { text: 'Zum Eingang →', sprung: { seite: 'eingang', reiter: null, id: null } },
      },
      {
        frage: 'Verschwindet eine Warnung, wenn ich einen Abschnitt zuklappe?',
        antwort:
          'Nein. Warnungen, „vorläufig“ und Fehler bleiben immer sichtbar – auch in der Kurzzeile eines zugeklappten Abschnitts.',
      },
    ],
  },
  {
    kennung: 'tastatur',
    titel: 'Tastatur',
    kurz: 'Strg K, Tab, Enter, Esc',
    fragen: [
      {
        frage: 'Welche Tasten gibt es?',
        antwort: (
          <dl className="sy-tasten">
            <dt>
              <kbd>Strg</kbd> + <kbd>K</kbd>
            </dt>
            <dd>Suche öffnen – von überall</dd>
            <dt>
              <kbd>Tab</kbd> / <kbd>Umschalt</kbd> + <kbd>Tab</kbd>
            </dt>
            <dd>zum nächsten / vorigen Knopf oder Feld</dd>
            <dt>
              <kbd>Enter</kbd> oder <kbd>Leertaste</kbd>
            </dt>
            <dd>Knopf auslösen, Zeile öffnen, Abschnitt auf- oder zuklappen</dd>
            <dt>
              <kbd>Esc</kbd>
            </dt>
            <dd>Fenster in der Mitte, Erklärung „?“ oder die Seitenleiste im schmalen Fenster schließen</dd>
            <dt>
              <kbd>↑</kbd> / <kbd>↓</kbd>
            </dt>
            <dd>in der Suche und im Haushaltsmenü den nächsten Eintrag wählen</dd>
          </dl>
        ),
      },
    ],
  },
];

export function Hilfe() {
  return (
    <div className="sy-stapel" data-hilfe>
      {THEMEN.map((t, i) => (
        <Abschnitt
          key={t.kennung}
          titel={t.titel}
          merken={`hilfe.${t.kennung}`}
          offen={i === 0}
          kurz={t.kurz}
          merkmale={{ 'aria-label': t.titel, 'data-hilfe-thema': t.kennung }}
        >
          <dl className="sy-fragen">
            {t.fragen.map((f) => (
              <div key={f.frage} className="sy-frage">
                <dt>{f.frage}</dt>
                <dd>
                  {f.antwort}
                  {f.ziel && (
                    <span className="sy-frage__ziel">
                      <button type="button" className="knopf knopf--klein" onClick={() => springen(f.ziel!.sprung)}>
                        {f.ziel.text}
                      </button>
                    </span>
                  )}
                </dd>
              </div>
            ))}
          </dl>
        </Abschnitt>
      ))}
    </div>
  );
}
