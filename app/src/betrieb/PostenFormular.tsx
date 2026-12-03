// Journalzeile erfassen oder ändern: Buchung zuordnen (auch privat bezahlt) oder bar ohne Bankbewegung.
import { useState, type FormEvent } from 'react';
import { aufrufen } from '../api';
import { useAktion } from '../besitz/aktion';
import type { Auswahl, PostenEingabe } from '../vertrag/betrieb';
import { Fehler, TextFeld, WahlFeld } from './teile';
import { melden } from '../teile/Meldungen';

interface Eigenschaften {
  start: PostenEingabe;
  auswahl: Auswahl;
  onFertig: () => void;
  onAbbrechen: () => void;
  /** Mit Kennung steht „Speichern“ in der Fußleiste des Dialogs (ohne eigene Knöpfe im Formular). */
  formId?: string;
}

export function PostenFormular({ start, auswahl, onFertig, onAbbrechen, formId }: Eigenschaften) {
  const [e, setE] = useState<PostenEingabe>(start);
  const aktion = useAktion();
  const setze = (teil: Partial<PostenEingabe>) => setE((alt) => ({ ...alt, ...teil }));
  const mitBuchung = e.umsatz_id !== null;
  const mitUst = ['einnahme', 'ausgabe', 'anschaffung'].includes(e.art);
  // Bar gibt es nur als Einnahme oder Ausgabe; alles andere braucht eine Buchung.
  const arten = mitBuchung ? auswahl.arten : auswahl.arten.filter((a) => ['einnahme', 'ausgabe'].includes(a.wert));

  const speichern = async (ereignis: FormEvent) => {
    ereignis.preventDefault();
    const ok = await aktion.ausfuehren(() => aufrufen('betrieb_posten_speichern', { eingabe: e }));
    if (ok) {
      melden('Im Journal gespeichert.');
      onFertig();
    }
  };

  return (
    <form id={formId} className="bt-formular" onSubmit={(x) => void speichern(x)} aria-label="Journalzeile">
      <WahlFeld titel="Was ist das?" wert={e.art} onWert={(art) => setze({ art })} punkte={arten} />
      {e.art === 'ausgabe' && (
        <WahlFeld
          titel="Zeile der Anlage EÜR"
          wert={e.zeile}
          onWert={(zeile) => setze({ zeile })}
          punkte={[{ wert: '', text: 'Bitte wählen …' }, ...auswahl.zeilen_ausgabe]}
        />
      )}
      {e.art === 'einnahme' && (
        <WahlFeld titel="Zeile der Anlage EÜR" wert={e.zeile} onWert={(zeile) => setze({ zeile })} punkte={auswahl.zeilen_einnahme} />
      )}
      <TextFeld titel="Wofür" wert={e.text} onWert={(text) => setze({ text })} />
      <TextFeld titel="Von wem / an wen" wert={e.partner} onWert={(partner) => setze({ partner })} />
      <div className="bt-formular__zeile">
        {!mitBuchung && (
          <TextFeld
            titel="Gezahlt am"
            wert={e.zahlungsdatum}
            onWert={(zahlungsdatum) => setze({ zahlungsdatum })}
            datum
          />
        )}
        <TextFeld
          titel={mitBuchung ? 'Davon für den Betrieb in €' : 'Betrag in €'}
          hinweis={mitBuchung ? 'höchstens der Betrag der Buchung' : undefined}
          wert={e.betrag}
          onWert={(betrag) => setze({ betrag })}
          platzhalter="z. B. 59,90"
          zahl
        />
      </div>
      {mitUst && (
        <WahlFeld
          titel="Umsatzsteuer im Betrag"
          hinweis="Zählt nur bei Regelbesteuerung; als Kleinunternehmer immer ohne."
          wert={String(e.ust_satz)}
          onWert={(satz) => setze({ ust_satz: Number(satz) })}
          punkte={auswahl.ust_saetze}
        />
      )}
      {e.art === 'kreditrate' && (
        <TextFeld
          titel="Zinsanteil in €"
          hinweis="Leer = aus dem Tilgungsplan des verknüpften Kredits. Nur der Zins ist Betriebsausgabe."
          wert={e.zins}
          onWert={(zins) => setze({ zins })}
          zahl
        />
      )}
      <div className="bt-formular__zeile">
        <TextFeld
          titel="Rechnung vom"
          wert={e.rechnungsdatum}
          onWert={(rechnungsdatum) => setze({ rechnungsdatum })}
          datum
        />
        <TextFeld
          titel="Leistung am"
          wert={e.leistungsdatum}
          onWert={(leistungsdatum) => setze({ leistungsdatum })}
          datum
        />
      </div>
      <label className="bt-haken">
        <input type="checkbox" checked={e.regelmaessig} onChange={(x) => setze({ regelmaessig: x.target.checked })} />
        Regelmäßige Zahlung (Miete, Beitrag, Vorauszahlung)
      </label>
      <TextFeld titel="Notiz" wert={e.notiz} onWert={(notiz) => setze({ notiz })} />
      <Fehler text={aktion.fehler} />
      {!formId && (
        <div className="reihe">
          <button type="submit" className="knopf knopf--dunkel" disabled={aktion.laeuft}>
            Speichern
          </button>
          <button type="button" className="knopf" onClick={onAbbrechen}>
            Abbrechen
          </button>
        </div>
      )}
    </form>
  );
}
