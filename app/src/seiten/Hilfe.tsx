// V6 · Hilfe: kurze Fragen und Antworten in aufklappbaren Abschnitten. Nur Text, keine Zahlen
// aus dem Haushalt. Sprünge führen an den Ort, um den es geht.
import type { ReactNode } from 'react';
import { UeberProgramm } from '../update/UeberProgramm';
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
          'Links steht die Seitenleiste mit den Gruppen Überblick, Geld, Plan, Verträge, Besitz, Steuern und System. Ein Klick auf eine Gruppe klappt sie auf; darunter stehen ihre Seiten. Oben in der Kopfleiste stehen „Suchen oder fragen“, „+ Neu“ und das Haushaltsmenü.',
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
          'Über Kontoauszüge (PDF) und Exporte aus Bank oder Finanz-App (CSV, camt, Excel – z. B. aus Finanzguru oder finanzblick) im Eingang, über den beobachteten Ordner, Paperless oder von Hand über „+ Neu“. Einen direkten Abruf bei der Bank gibt es bewusst nicht. Den Stand eines Kontos belegt der Kontoauszug – oder, schwächer, ein Abgleich mit dem Stand laut Banking-App.',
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
    // Schritt 10: die neuen Bedienwege, je kurz mit Sprung.
    kennung: 'wege',
    titel: 'Schneller ans Ziel',
    kurz: 'Befehle mit Strg K, Hineinsehen in Auswertungen, „Erklären lassen“, Budget ziehen, Stand abgleichen',
    fragen: [
      {
        frage: 'Was kann „Suchen oder fragen“?',
        antwort:
          'Drei Dinge in einem Fenster (Strg K oder die Taste „/“): suchen, fragen und feste Befehle ausführen – etwa „gehe zu Monatsabschluss“, „neue Buchung“, „Stand von Tagesgeld abgleichen: 4.500 €“, „Regel anlegen für Wochenmarkt → Lebensmittel“, „Umbuchung vormerken“, „Budget Lebensmittel auf 500 € setzen“ oder „Erklärungen: nie“. Das leere Fenster zeigt die Liste der Befehle. Mit KI genügt ein eigener Satz; ohne KI erkennt das Programm die Stichworte und fragt nach, was fehlt.',
      },
      {
        frage: 'Ändert ein Befehl sofort etwas?',
        antwort:
          'Nein. Was Daten ändert, zeigt zuerst eine Vorschau: vorher, nachher und die Wirkung. Erst „Übernehmen“ führt aus; danach steht unten rechts eine Meldung mit „Rückgängig“. Beträge und Tage stammen immer aus Ihrer Eingabe, nie von der KI. Überwiesen, gekündigt oder abgegeben wird nichts.',
      },
      {
        frage: 'Wie komme ich von einer Summe zu den Buchungen dahinter?',
        antwort:
          'Unter Überblick › Auswertungen mit der Ansicht „Ausgaben durchsehen“: Ein Klick auf einen Bereich zeigt die Unterbereiche, dann die Gegenparteien, dann die Buchungen. Die Zeilen einer Ebene ergeben genau ihre Summe. Oben steht der Weg; ein Klick darauf oder Esc führt zurück. Aus anderen Diagrammen führt „Hineinsehen →“ am Wert eines Bereichs dorthin.',
        ziel: { text: 'Zu den Auswertungen →', sprung: { seite: 'auswertungen', reiter: null, id: null } },
      },
      {
        frage: 'Wie lege ich im Diagramm einen Zeitraum fest?',
        antwort:
          'In „Ausgaben durchsehen“ über die Monatssäulen ziehen: Der Abschnitt gilt dann für alle Zahlen darunter. Ein Klick wählt einen Monat, Umschalt + Klick erweitert, ein Klick auf den einzigen gewählten Monat hebt die Wahl auf. Mit der Tastatur: Pfeiltasten bewegen, Enter wählt, Umschalt + Pfeil erweitert, Esc hebt auf.',
      },
      {
        frage: 'Was steckt hinter „…“ an einer Zeile?',
        antwort:
          'Das Aktionsmenü (auch mit Rechtsklick): „Buchungen zeigen“, „Budget festlegen“, „Regel anlegen“, „Erklären lassen“ und „Wie gerechnet?“ – je nachdem, was zur Zeile passt.',
      },
      {
        frage: 'Was macht „Erklären lassen“?',
        antwort:
          'Das Programm stellt die Belege zu einer Zahl zusammen: die größten Teile, die größten Buchungen, den Vergleich mit dem Vorjahr und neue Gegenparteien. Ist eine KI angebunden, formuliert sie daraus einen kurzen Text; jede Zahl darin wird gegen die Belege geprüft. Ohne KI – oder wenn die Prüfung etwas findet – steht ein fester Satz des Programms da. Klein darunter steht, woher Zahlen und Text stammen.',
      },
      {
        frage: 'Wie ändere ich ein Budget?',
        antwort:
          'Im Monatsblatt und in „Budgets im Blick“ auf Start mit „Budget ziehen“: Der Regler zeigt sofort, was noch frei wäre und was laut Plan übrig bliebe. Gespeichert wird erst mit „Übernehmen“ (ab dem laufenden Monat), „Zurücksetzen“ verwirft; die Meldung danach bietet „Rückgängig“. Dasselbe geht über „Budget festlegen“ im Aktionsmenü einer Auswertung und über den Befehl „Budget … setzen“.',
        ziel: { text: 'Zum Monatsblatt →', sprung: { seite: 'plan', reiter: 'monatsblatt', id: null } },
      },
      {
        frage: 'Ich habe keine Kontoauszüge – wie stimmen meine Kontostände trotzdem?',
        antwort:
          'Im Dialog eines Kontos unter „Stand abgleichen“ den Stand laut Banking-App mit Datum eintragen. Passt er, gilt das Konto bis zu diesem Tag als belegt („laut Banking-App“); beim ersten Mal rechnet das Programm den Anfangsstand daraus zurück. Weicht er ab, zeigt es die Differenz und hilft beim Suchen (doppelte Umsätze, Lücken). Ein Kontoauszug bleibt der stärkere Nachweis.',
        ziel: { text: 'Zu den Konten →', sprung: { seite: 'geld', reiter: 'konten', id: null } },
      },
      {
        frage: 'Was ist „Aufgefallen“ auf Start?',
        antwort:
          'Das Programm sucht nach dem Einlesen und höchstens einmal am Tag selbst nach Auffälligem: ungewöhnliche Buchungen, Ausreißer, Trends, Preiserhöhungen, nahe Fristen und Prognosen. Jede Zahl hat ihren Rechenweg; eine KI ordnet und formuliert nur. „Später“ blendet einen Fund sieben Tage aus, „Nicht interessant“ dauerhaft – und zeigt Ähnliches künftig seltener.',
        ziel: { text: 'Zu Start →', sprung: { seite: 'start', reiter: null, id: null } },
      },
    ],
  },
  {
    // die neuen Wege aus Schritt 7, je kurz mit Sprung.
    kennung: 'neu',
    titel: 'Auswertungen, KI und Vorschläge',
    kurz: 'Auswertungen, Frage an die KI, Start anpassen, Rückfragen, Händlerwissen, Karten, Vorschläge',
    fragen: [
      {
        frage: 'Wie sehe ich, wofür das Geld ausgegeben wird?',
        antwort:
          'Unter Überblick › Auswertungen: fertige Ansichten wie „Ausgaben nach Kategorie“ oder „Überschuss je Monat“. Zeitraum, Konto und Person stehen oben, die Abfrage darüber lässt sich ändern. Ein Klick auf einen Wert zeigt die Buchungen dazu. Umbuchungen zwischen eigenen Konten zählen nie als Ausgabe.',
        ziel: { text: 'Zu den Auswertungen →', sprung: { seite: 'auswertungen', reiter: null, id: null } },
      },
      {
        frage: 'Kann ich der KI eine Frage zu meinen Finanzen stellen?',
        antwort:
          'Ja, in den Auswertungen unter „Was möchten Sie wissen?“. Die KI übersetzt die Frage nur in eine Abfrage – gerechnet wird im Programm, und die Abfrage steht danach als änderbare Auswahl da. Ohne KI erkennt das Programm Stichworte wie „Lebensmittel je Monat im Oktober“.',
        ziel: { text: 'Zu den Auswertungen →', sprung: { seite: 'auswertungen', reiter: null, id: null } },
      },
      {
        frage: 'Wie passe ich den Start an?',
        antwort:
          'Unten auf Start mit „Start anpassen …“: Kacheln ein- und ausblenden und verschieben. Eine Auswertung kommt mit „Auf den Start legen“ als eigene Kachel dazu; gespeichert wird die Abfrage, gerechnet wird bei jedem Anzeigen neu.',
        ziel: { text: 'Zu Start →', sprung: { seite: 'start', reiter: null, id: null } },
      },
      {
        frage: 'Was sind Rückfragen der KI?',
        antwort:
          'Ist sich die KI beim Vergeben der Kategorien nicht sicher, fragt sie nach statt zu raten: Sie sehen die Buchung, die Frage und zwei bis vier Antworten, dazu „Andere Kategorie“, „Nicht zuordnen“ und „Später“. Mit dem Haken gilt die Antwort künftig als Regel. Offene Rückfragen stehen in „Zu erledigen“.',
        ziel: { text: 'Zu KI und Automatik →', sprung: { seite: 'ki', reiter: 'automatik-und-datenschutz', id: null } },
      },
      {
        frage: 'Was ist das Händlerwissen?',
        antwort:
          'Eine eingebaute Liste bekannter Händler und Anbieter (Supermärkte, Tankstellen, Versandhandel …). Damit ordnet das Programm viele Buchungen auch ohne KI einer Kategorie zu. Passt eine Zuordnung nicht, ändern Sie sie in der Buchung – auf Wunsch „künftig immer so“.',
        ziel: { text: 'Zu den Buchungen →', sprung: { seite: 'geld', reiter: 'buchungen', id: null } },
      },
      {
        frage: 'Wo trage ich die Kartennummer einer Kreditkarte ein?',
        antwort:
          'Im Konto mit der Art „Kreditkarte“ im Feld „Kartennummer“. Gespeichert wird nur die gekürzte Form (z. B. die letzten vier Ziffern). Damit findet das Programm beim Einlesen einer Abrechnung das richtige Konto.',
        ziel: { text: 'Zu Konten und Banken →', sprung: { seite: 'einstellungen', reiter: 'konten-und-banken', id: null } },
      },
      {
        frage: 'Woher kommen die Bankzeichen, und kann ich ein eigenes Bild nehmen?',
        antwort:
          'Das Zeichen vor einem Konto entsteht aus dem Namen der Bank; gleiche Bank, gleiche Farbe. Im Konto lässt sich stattdessen ein eigenes Bild wählen (PNG, JPEG oder WebP). Es wird verkleinert gespeichert und lässt sich wieder entfernen.',
        ziel: { text: 'Zu Konten und Banken →', sprung: { seite: 'einstellungen', reiter: 'konten-und-banken', id: null } },
      },
      {
        frage: 'Kann ich ein KI-Modell auf dem eigenen PC nutzen?',
        antwort:
          'Ja. Unter System › Anbindungen die Adresse des eigenen Modells eintragen (Programme wie Ollama oder LM Studio bieten eine passende Schnittstelle). Lokale Modelle antworten oft langsam: Unten rechts zeigt das Programm, woran die KI arbeitet, mit „Abbrechen“. Die Seiten bleiben währenddessen benutzbar; die Wartezeit lässt sich bei der Anbindung verlängern.',
        ziel: { text: 'Zu Anbindungen →', sprung: { seite: 'ki', reiter: 'anbindungen', id: null } },
      },
      {
        frage: 'Wie plane ich eine regelmäßige Umbuchung?',
        antwort:
          'Erkannte Umbuchungen zwischen eigenen Konten (z. B. eine Sparrate) stehen unter Verträge › „In den Buchungen gefunden“ und in „Zu erledigen“. „Als regelmäßige Umbuchung planen …“ öffnet das Formular: von Konto, an Konto, Betrag, wie oft, nächster Termin. Die Umbuchung erscheint dann in Vorschau und Monatsblatt und zählt nicht als Ausgabe. Überwiesen wird nichts.',
        ziel: { text: 'Zu den Verträgen →', sprung: { seite: 'vertraege', reiter: null, id: null } },
      },
      {
        frage: 'Was sind Vertragsvorschläge?',
        antwort:
          'Wiederkehrende Abbuchungen, hinter denen ein Vertrag stecken kann, gruppiert wie die Vertragsliste (Wohnen und Energie, Versicherungen, Kredite …). „Vertrag anlegen …“ öffnet das Formular vorausgefüllt; „Ausgewählte anlegen“ legt mehrere auf einmal an, mit „Rückgängig“. Offensichtlich keine Verträge (Einkäufe, Kreditkarten-Abrechnungen) stehen unter „ausgeblendet“. Angelegt wird nur, was Sie bestätigen.',
        ziel: { text: 'Zu den Verträgen →', sprung: { seite: 'vertraege', reiter: null, id: null } },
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
          'Indem der fehlende Nachweis kommt. Einen Kontostand belegt der Kontoauszug der Bank (mit stimmender Saldenprobe) oder – schwächer – ein Abgleich mit dem Stand laut Banking-App im Dialog des Kontos („Stand abgleichen“). Exporte und zugeordnete Kategorien zählen mit, belegen ihn aber nicht. Bei anderen Zahlen fehlt etwa ein Kurs oder ein Beleg. Warum genau, steht bei der Zahl und hinter „1 Konto vorläufig“ oben; was zu tun ist, in „Zu erledigen“ auf Start.',
        ziel: { text: 'Zum Eingang →', sprung: { seite: 'eingang', reiter: null, id: null } },
      },
      {
        frage: 'Verschwindet eine Warnung, wenn ich einen Abschnitt zuklappe?',
        antwort:
          'Nein. Warnungen, „vorläufig“ und Fehler bleiben immer sichtbar – auch in der Kurzzeile eines zugeklappten Abschnitts.',
      },
      {
        frage: 'Wo steht, warum genau eine Zahl vorläufig ist?',
        antwort:
          'Am Zeichen „vorläufig“ selbst: Ein Klick (oder der Mauszeiger darauf) zeigt den Grund in einem Satz. Die ganze Begründung mit Abhilfe steht im Dialog des Kontos und hinter „1 Konto vorläufig“ oben. Ab wie vielen Tagen ohne Nachweis ein Kontostand als vorläufig gilt, lässt sich einstellen (System › Berechnung › Eingang und Kontoauszüge).',
        ziel: { text: 'Zur Berechnung →', sprung: { seite: 'einstellungen', reiter: 'berechnung', id: null } },
      },
      {
        frage: 'Kann ich Hinweise ausblenden?',
        antwort:
          'Ja. Hinweise sind die einzeiligen Erläuterungen auf den Seiten. „Verstanden“ blendet einen Hinweis für diesen Haushalt dauerhaft aus; unter System › Haushalt › „Hinweise und Erklärungen“ lassen sich alle wieder zeigen oder ganz abschalten. Warnungen („Achtung“) lassen sich nie ausblenden; Erklärungen stehen hinter dem „?“.',
        ziel: { text: 'Zum Haushalt →', sprung: { seite: 'einstellungen', reiter: 'haushalt', id: null } },
      },
      {
        frage: 'Ich brauche einen Bereich nicht – kann er verschwinden?',
        antwort:
          'Ja. Unter System › Haushalt › „Module“ lassen sich Bereiche wie Betrieb, Energie, Nebenkosten oder Steuern ausblenden. Sie fehlen dann im Menü, in „+ Neu“ und in „Zu erledigen“. Die Daten bleiben erhalten; nach dem Einblenden ist alles wieder da.',
        ziel: { text: 'Zum Haushalt →', sprung: { seite: 'einstellungen', reiter: 'haushalt', id: null } },
      },
    ],
  },
  {
    kennung: 'tastatur',
    titel: 'Tastatur',
    kurz: 'Strg K, „/“, Strg N, Tab, Enter, Esc',
    fragen: [
      {
        frage: 'Welche Tasten gibt es?',
        antwort: (
          <dl className="sy-tasten">
            <dt>
              <kbd>Strg</kbd> + <kbd>K</kbd>
            </dt>
            <dd>„Suchen oder fragen“ öffnen – von überall (suchen, fragen, Befehle)</dd>
            <dt>
              <kbd>/</kbd>
            </dt>
            <dd>dasselbe, solange nicht gerade in einem Feld getippt wird</dd>
            <dt>
              <kbd>Strg</kbd> + <kbd>N</kbd>
            </dt>
            <dd>„+ Neu“ öffnen</dd>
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
            <dd>in „Suchen oder fragen“ und in Menüs den nächsten Eintrag wählen</dd>
            <dt>
              <kbd>←</kbd> / <kbd>→</kbd>
            </dt>
            <dd>im Monatsdiagramm von „Ausgaben durchsehen“ den Monat wechseln; mit <kbd>Umschalt</kbd> den Abschnitt erweitern</dd>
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
      {/* Schritt 8 · R: Version, Lizenz und Updates */}
      <UeberProgramm />
    </div>
  );
}
