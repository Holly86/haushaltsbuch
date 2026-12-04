import { useEffect, useId, useState } from 'react';
import { datenGeaendert } from '../ansicht';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { Abschnitt } from '../teile/Abschnitt';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Kennzahl } from '../vertrag';
import type {
  AenderungArt,
  AenderungEingabe,
  SzenarienAnsicht,
  SzenarioEingabe,
  SzenarioErgebnis,
} from '../vertrag/plan';
import { Rueckfrage } from './Rueckfrage';
import { DatumFeld } from '../teile/DatumFeld';
import { melden } from '../teile/Meldungen';

interface Eigenschaften {
  ansicht: SzenarienAnsicht;
  /** Das Szenario beim Öffnen (gespeichert oder leer). */
  start: SzenarioEingabe;
  onSchliessen: () => void;
}

const ARTEN: { wert: AenderungArt; text: string }[] = [
  { wert: 'verschieben', text: 'Ein Termin kommt später oder früher' },
  { wert: 'ausblenden', text: 'Ein Posten fällt weg' },
  { wert: 'betrag', text: 'Ein Betrag ändert sich ab einem Monat' },
  { wert: 'sparrate', text: 'Jeden Monat zusätzlich sparen' },
  { wert: 'einmalig', text: 'Einmalige Ausgabe oder Einnahme' },
  { wert: 'neu', text: 'Neuer regelmäßiger Posten' },
];

function leer(art: AenderungArt, ansicht: SzenarienAnsicht): AenderungEingabe {
  return {
    art,
    posten_id: ansicht.auswahl.posten[0]?.id ?? null,
    konto_id: ansicht.auswahl.konten[0]?.id ?? null,
    gegenkonto_id: null,
    tage: art === 'verschieben' ? 30 : null,
    monat: ansicht.auswahl.monate[1]?.wert ?? ansicht.auswahl.monate[0]?.wert ?? '',
    nur_monat: false,
    betrag: '',
    datum: art === 'einmalig' ? ansicht.heute : '',
    name: '',
    einnahme: false,
    rhythmus: art === 'neu' ? (ansicht.auswahl.rhythmen[0]?.wert ?? 'monatlich') : '',
    tag: art === 'neu' ? 1 : null,
  };
}

/** Eine Zeile „heute geplant → im Szenario“ mit beiden Kennzahlen. */
function Vergleich({ titel, vorher, nachher }: { titel: string; vorher: Kennzahl; nachher: Kennzahl }) {
  return (
    <>
      <li>
        <span>
          {titel}, heute geplant
          {vorher.untertitel && titel.startsWith('Tiefster') && <span className="leise"> · {vorher.untertitel}</span>}
        </span>
        <span className="zahl" data-kennzahl={vorher.schluessel}>
          {vorher.betrag.text}
        </span>
      </li>
      <li className="rechenweg__ergebnis">
        <span>
          im Szenario
          {nachher.untertitel && titel.startsWith('Tiefster') && <span className="leise"> · {nachher.untertitel}</span>}
        </span>
        <span className="zahl" data-kennzahl={nachher.schluessel}>
          {nachher.betrag.text}
        </span>
      </li>
    </>
  );
}

/**
 * Seitenpanel eines Szenarios: Änderungen zusammenstellen, Wirkung je Konto sehen (vom Kern gerechnet),
 * speichern – und nur auf ausdrücklichen Wunsch in den Plan übernehmen.
 */
export function SzenarioPanel({ ansicht, start, onSchliessen }: Eigenschaften) {
  const [szenario, setSzenario] = useState<SzenarioEingabe>(start);
  const [ergebnis, setErgebnis] = useState<SzenarioErgebnis | null>(null);
  const [neu, setNeu] = useState<AenderungEingabe | null>(start.aenderungen.length === 0 ? leer('verschieben', ansicht) : null);
  const [weg, setWeg] = useState<string | null>(null);
  const [frage, setFrage] = useState<'uebernehmen' | 'loeschen' | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [meldung, setMeldung] = useState<string | null>(null);
  const feld = useId();

  // Jede Änderung der Liste rechnet der Kern neu durch.
  const rechnen = (naechstes: SzenarioEingabe, danach?: () => void) => {
    setFehler(null);
    aufrufen('plan_szenario_rechnen', { szenario: naechstes })
      .then((antwort) => {
        setSzenario(naechstes);
        setErgebnis(antwort);
        danach?.();
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  useEffect(() => {
    rechnen(start);
    // Nur beim Öffnen; danach rechnet jede Änderung selbst.
  }, []);

  const hinzufuegen = () => {
    if (!neu) return;
    rechnen({ ...szenario, aenderungen: [...szenario.aenderungen, neu] }, () => setNeu(null));
  };
  const entfernen = (nummer: number) =>
    rechnen({ ...szenario, aenderungen: szenario.aenderungen.filter((_, n) => n !== nummer) });

  const fertig = (text: string) => {
    datenGeaendert();
    if (!imProgramm) {
      setMeldung('Vorschau: Hier würde jetzt gespeichert. Es wurde nichts geändert.');
    } else {
      // Gespeichert, übernommen oder gelöscht: Dialog zu, Meldung unten rechts.
      onSchliessen();
      melden(text);
    }
  };

  const speichern = () => {
    setFehler(null);
    setMeldung(null);
    aufrufen('plan_szenario_speichern', { szenario })
      .then((id) => {
        if (imProgramm) setSzenario({ ...szenario, id });
        fertig('Szenario gespeichert. Der Plan ist unverändert.');
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  const bestaetigt = () => {
    const art = frage;
    setFrage(null);
    if (szenario.id === null || art === null) return;
    const befehl = art === 'uebernehmen' ? 'plan_szenario_uebernehmen' : 'plan_szenario_loeschen';
    aufrufen(befehl, { id: szenario.id })
      .then(() => fertig(art === 'uebernehmen' ? 'Szenario in den Plan übernommen.' : 'Szenario gelöscht.'))
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  const setzeNeu = (teil: Partial<AenderungEingabe>) => neu && setNeu({ ...neu, ...teil });
  const posten = (
    <div className="feld">
      <label htmlFor={`${feld}-posten`}>Planposten</label>
      <select
        id={`${feld}-posten`}
        className="auswahl"
        value={neu?.posten_id ?? ''}
        onChange={(e) => setzeNeu({ posten_id: Number(e.target.value) })}
      >
        {ansicht.auswahl.posten.map((p) => (
          <option key={p.id} value={p.id}>
            {p.name}
          </option>
        ))}
      </select>
    </div>
  );
  const monat = (titel: string) => (
    <div className="feld">
      <label htmlFor={`${feld}-monat`}>{titel}</label>
      <select
        id={`${feld}-monat`}
        className="auswahl"
        value={neu?.monat ?? ''}
        onChange={(e) => setzeNeu({ monat: e.target.value })}
      >
        {ansicht.auswahl.monate.map((m) => (
          <option key={m.wert} value={m.wert}>
            {m.text}
          </option>
        ))}
      </select>
    </div>
  );
  const betrag = (titel: string) => (
    <div className="feld">
      <label htmlFor={`${feld}-betrag`}>{titel}</label>
      <input
        id={`${feld}-betrag`}
        className="eingabe zahl"
        inputMode="decimal"
        placeholder="0,00"
        value={neu?.betrag ?? ''}
        onChange={(e) => setzeNeu({ betrag: e.target.value })}
      />
    </div>
  );
  const konto = (titel: string, wert: number | null, setzen: (id: number | null) => void, leerText?: string) => (
    <div className="feld">
      <label htmlFor={`${feld}-${titel}`}>{titel}</label>
      <select
        id={`${feld}-${titel}`}
        className="auswahl"
        value={wert ?? ''}
        onChange={(e) => setzen(e.target.value === '' ? null : Number(e.target.value))}
      >
        {leerText && <option value="">{leerText}</option>}
        {ansicht.auswahl.konten.map((k) => (
          <option key={k.id} value={k.id}>
            {k.name}
          </option>
        ))}
      </select>
    </div>
  );

  const betroffen = ergebnis?.wirkung.filter((w) => w.konto_id === null || w.geaendert) ?? [];

  const fuss = (
    <>
      {szenario.id !== null && (
        <>
          <button type="button" className="knopf" onClick={() => setFrage('loeschen')}>
            Löschen
          </button>
          <button type="button" className="knopf" onClick={() => setFrage('uebernehmen')}>
            In den Plan übernehmen
          </button>
        </>
      )}
      <button type="button" className="knopf knopf--haupt" disabled={szenario.aenderungen.length === 0} onClick={speichern}>
        Szenario speichern
      </button>
    </>
  );

  return (
    <Seitenpanel
      titel={start.id === null ? 'Neues Szenario' : szenario.name || 'Szenario'}
      untertitel="Was wäre wenn · simuliert, der Plan bleibt unverändert"
      onSchliessen={onSchliessen}
      fuss={fuss}
    >
      <div className="plan-formular">
        <div className="feld">
          <label htmlFor={`${feld}-name`}>Name des Szenarios</label>
          <input
            id={`${feld}-name`}
            className="eingabe"
            value={szenario.name}
            placeholder="zum Beispiel: Gehalt kommt später"
            onChange={(e) => setSzenario({ ...szenario, name: e.target.value })}
          />
        </div>
      </div>

      <Abschnitt
        flach
        offen
        titel="Was wäre, wenn …"
        status={<span className="pille pille--neutral">{szenario.aenderungen.length}</span>}
      >
      {szenario.aenderungen.length === 0 && <p className="karte__leer">Noch keine Änderung. Fügen Sie unten eine hinzu.</p>}
      {szenario.aenderungen.map((_, nummer) => (
        <div key={nummer} className="plan-buchung">
          <div>{ergebnis?.aenderungen[nummer] ?? '…'}</div>
          <div className="plan-buchung__rechts">
            <button type="button" className="knopf knopf--klein" onClick={() => entfernen(nummer)}>
              Entfernen
            </button>
          </div>
        </div>
      ))}

      {neu ? (
        <div className="plan-abschnitt" data-szenario-neu>
          <h3>Änderung hinzufügen</h3>
          <div className="plan-formular szenario-formular">
            <div className="feld">
              <label htmlFor={`${feld}-art`}>Art der Änderung</label>
              <select
                id={`${feld}-art`}
                className="auswahl"
                value={neu.art}
                onChange={(e) => setNeu(leer(e.target.value as AenderungArt, ansicht))}
              >
                {ARTEN.map((a) => (
                  <option key={a.wert} value={a.wert}>
                    {a.text}
                  </option>
                ))}
              </select>
            </div>
            {neu.art === 'verschieben' && (
              <>
                {posten}
                <div className="feld">
                  <label htmlFor={`${feld}-tage`}>Tage später (mit Minus: früher)</label>
                  <input
                    id={`${feld}-tage`}
                    className="eingabe zahl"
                    type="number"
                    value={neu.tage ?? ''}
                    onChange={(e) => setzeNeu({ tage: e.target.value === '' ? null : Number(e.target.value) })}
                  />
                </div>
                <span className="plan-formular__hilfe">Verschoben wird der nächste offene Termin.</span>
              </>
            )}
            {neu.art === 'ausblenden' && (
              <>
                {posten}
                {monat(neu.nur_monat ? 'In diesem Monat' : 'Ab diesem Monat')}
                <label className="plan-haken">
                  <input
                    type="checkbox"
                    checked={neu.nur_monat}
                    onChange={(e) => setzeNeu({ nur_monat: e.target.checked })}
                  />
                  nur in diesem einen Monat
                </label>
              </>
            )}
            {neu.art === 'betrag' && (
              <>
                {posten}
                <div className="plan-formular__paar">
                  {monat('Ab Monat')}
                  {betrag('Neuer Betrag in €')}
                </div>
              </>
            )}
            {neu.art === 'sparrate' && (
              <>
                <div className="plan-formular__paar">
                  {betrag('Im Monat in €')}
                  {monat('Ab Monat')}
                </div>
                <div className="plan-formular__paar">
                  {konto('Von Konto', neu.konto_id, (id) => setzeNeu({ konto_id: id }))}
                  {konto('Auf Konto', neu.gegenkonto_id, (id) => setzeNeu({ gegenkonto_id: id }), 'bleibt auf dem Konto')}
                </div>
                <span className="plan-formular__hilfe">Das Zurückgelegte zählt als gebunden, nicht als frei.</span>
              </>
            )}
            {neu.art === 'einmalig' && (
              <>
                <div className="feld">
                  <label htmlFor={`${feld}-wofuer`}>Wofür</label>
                  <input
                    id={`${feld}-wofuer`}
                    className="eingabe"
                    value={neu.name}
                    onChange={(e) => setzeNeu({ name: e.target.value })}
                  />
                </div>
                <div className="plan-formular__paar">
                  {betrag('Betrag in €')}
                  <div className="feld">
                    <label htmlFor={`${feld}-datum`}>Am</label>
                    <DatumFeld id={`${feld}-datum`} wert={neu.datum} onWert={(datum) => setzeNeu({ datum })} />
                  </div>
                </div>
                {konto('Konto', neu.konto_id, (id) => setzeNeu({ konto_id: id }))}
                <label className="plan-haken">
                  <input
                    type="checkbox"
                    checked={neu.einnahme}
                    onChange={(e) => setzeNeu({ einnahme: e.target.checked })}
                  />
                  Es kommt Geld (Einnahme)
                </label>
              </>
            )}
            {neu.art === 'neu' && (
              <>
                <div className="feld">
                  <label htmlFor={`${feld}-wofuer-neu`}>Wofür</label>
                  <input
                    id={`${feld}-wofuer-neu`}
                    className="eingabe"
                    value={neu.name}
                    placeholder="zum Beispiel: Streaming-Abo"
                    onChange={(e) => setzeNeu({ name: e.target.value })}
                  />
                </div>
                <div className="plan-formular__paar">
                  {betrag('Betrag je Zahlung in €')}
                  <div className="feld">
                    <label htmlFor={`${feld}-rhythmus`}>Wie oft</label>
                    <select
                      id={`${feld}-rhythmus`}
                      className="auswahl"
                      value={neu.rhythmus ?? 'monatlich'}
                      onChange={(e) => setzeNeu({ rhythmus: e.target.value })}
                    >
                      {ansicht.auswahl.rhythmen.map((r) => (
                        <option key={r.wert} value={r.wert}>
                          {r.text}
                        </option>
                      ))}
                    </select>
                  </div>
                </div>
                <div className="plan-formular__paar">
                  {monat('Ab Monat')}
                  <div className="feld">
                    <label htmlFor={`${feld}-tag`}>Am Tag im Monat</label>
                    <input
                      id={`${feld}-tag`}
                      className="eingabe zahl"
                      type="number"
                      min={1}
                      max={31}
                      value={neu.tag ?? ''}
                      onChange={(e) => setzeNeu({ tag: e.target.value === '' ? null : Number(e.target.value) })}
                    />
                  </div>
                </div>
                {konto('Konto', neu.konto_id, (id) => setzeNeu({ konto_id: id }))}
                <label className="plan-haken">
                  <input
                    type="checkbox"
                    checked={neu.einnahme}
                    onChange={(e) => setzeNeu({ einnahme: e.target.checked })}
                  />
                  Es kommt Geld (Einnahme)
                </label>
              </>
            )}
            <div className="reihe">
              <button type="button" className="knopf knopf--dunkel" onClick={hinzufuegen}>
                Hinzufügen und rechnen
              </button>
              {szenario.aenderungen.length > 0 && (
                <button type="button" className="knopf" onClick={() => setNeu(null)}>
                  Abbrechen
                </button>
              )}
            </div>
          </div>
        </div>
      ) : (
        <div className="karte__inhalt">
          <button type="button" className="knopf" onClick={() => setNeu(leer('verschieben', ansicht))}>
            + Änderung
          </button>
        </div>
      )}
      </Abschnitt>

      {fehler && (
        <div className="karte__inhalt">
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        </div>
      )}

      {ergebnis && szenario.aenderungen.length > 0 && (
        <>
          <Abschnitt
            flach
            offen
            titel="Wirkung"
            status={
              <>
                <span className={`pille pille--${ergebnis.zustand}`}>{ergebnis.bewertung}</span>
                <span className="pille pille--info">simuliert</span>
              </>
            }
            merkmale={{ 'data-szenario-wirkung': '' }}
          >
          <div className="plan-abschnitt">
            {ergebnis.saetze.map((satz, nummer) => (
              <span key={nummer}>{satz}</span>
            ))}
          </div>
          {betroffen.map((w) => {
            const kennung = String(w.konto_id ?? 'gesamt');
            return (
              <div key={kennung} data-wirkung={kennung}>
                <h3 className="abschnitt-titel">{w.name}</h3>
                <ul className="rechenweg">
                  <Vergleich titel="Tiefster Stand in 90 Tagen" vorher={w.niedrigster_vorher} nachher={w.niedrigster_nachher} />
                  <Vergleich titel="Frei bis zum nächsten Eingang" vorher={w.frei_vorher} nachher={w.frei_nachher} />
                  {w.prognose.map((p) => (
                    <Vergleich key={p.monate} titel={p.vorher.titel} vorher={p.vorher} nachher={p.nachher} />
                  ))}
                </ul>
                <div className="karte__inhalt" style={{ paddingTop: 0 }}>
                  <button
                    type="button"
                    className="knopf knopf--klein"
                    aria-expanded={weg === kennung}
                    onClick={() => setWeg(weg === kennung ? null : kennung)}
                  >
                    Wie gerechnet?
                  </button>
                </div>
                {weg === kennung &&
                  [w.niedrigster_nachher, w.frei_nachher, ...w.prognose.map((p) => p.nachher)].map((k) => (
                    <div key={k.schluessel}>
                      <h3 className="abschnitt-titel">
                        {k.titel} im Szenario{k.untertitel ? ` · ${k.untertitel}` : ''}
                      </h3>
                      <Rechenweg zeilen={k.rechenweg} ergebnisTitel="im Szenario" ergebnis={k.betrag} schluessel={k.schluessel} />
                    </div>
                  ))}
              </div>
            );
          })}
          </Abschnitt>
          {ergebnis.zahlungen.length > 0 && (
            <Abschnitt
              flach
              titel="Geänderte Zahlungen der nächsten 90 Tage"
              status={<span className="pille pille--neutral">{ergebnis.zahlungen.length}</span>}
            >
              {ergebnis.zahlungen.map((z, nummer) => (
                <div key={nummer} className="plan-buchung">
                  <div>
                    <strong>{z.text}</strong>
                    <div className="plan-buchung__unter">
                      {z.datum} · {z.konto} · {z.herkunft}
                    </div>
                  </div>
                  <span className="zahl fett">{z.betrag.text}</span>
                </div>
              ))}
            </Abschnitt>
          )}
        </>
      )}

      {meldung && (
        <div className="karte__inhalt">
          <div className="hinweis hinweis--info" role="status">
            {meldung}
          </div>
        </div>
      )}
      <div className="plan-abschnitt">
        <span className="leise">{ansicht.hinweis}</span>
      </div>

      {frage === 'uebernehmen' && (
        <Rueckfrage
          titel="In den Plan übernehmen?"
          text={`Alle Änderungen von „${szenario.name}“ werden in den echten Plan eingetragen (zuletzt gespeicherter Stand). Das Szenario gibt es danach nicht mehr. Gebucht oder überwiesen wird dadurch nichts.`}
          ja="Übernehmen"
          onJa={bestaetigt}
          onNein={() => setFrage(null)}
        />
      )}
      {frage === 'loeschen' && (
        <Rueckfrage
          titel="Szenario löschen?"
          text={`„${szenario.name}“ wird gelöscht. Der Plan bleibt, wie er ist.`}
          ja="Löschen"
          onJa={bestaetigt}
          onNein={() => setFrage(null)}
        />
      )}
    </Seitenpanel>
  );
}
