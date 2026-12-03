// P3 · Formular zum Anlegen und Ändern eines Vertrags (Dialog, die Liste bleibt sichtbar).
// Beträge, Zins und Daten liest der Kern; hier wird nichts gerechnet.
// R3: auch vorausgefüllt aus einem Vorschlag (`kopf` zeigt, woraus). Nach dem Speichern schließt
// der Dialog; die Meldung gibt, wer ihn geöffnet hat.
// Schritt 7 · V: `gegliedert` (für Vorschläge) – oben nur das Nötige (Name, Anbieter, Art, Konto,
// Zahlung), der Rest in zugeklappten Abschnitten; `fuss` steht am Ende des Formulars.
import { useEffect, useId, useState, type FormEvent, type ReactNode } from 'react';
import { Abschnitt } from '../teile/Abschnitt';
import { DatumFeld } from '../teile/DatumFeld';
import { Dialog } from '../teile/Dialog';
import type { Rhythmus } from '../vertrag/plan';
import type { Einheit, VertraegeAnsicht, VertragArt, VertragEingabe } from '../vertrag/vertraege';
import { Feld, Meldung, ausfuehren, type Rueckmeldung } from './teile';

interface Eigenschaften {
  ansicht: VertraegeAnsicht;
  start: VertragEingabe;
  onSchliessen: () => void;
  /** Gespeichert (auch in der Vorschau, dort mit id 0). `name` für die Meldung. */
  onGespeichert: (id: number, name: string) => void;
  /** Gelöscht (nur beim Ändern). */
  onGeloescht?: (name: string) => void;
  /** Über dem Formular, z. B. woraus ein Vorschlag vorausgefüllt wurde. */
  kopf?: ReactNode;
  untertitel?: string;
  merkmale?: Record<string, string>;
  /** Schritt 7 · V: Wichtiges oben, der Rest in zugeklappten Abschnitten (Vorschlag). */
  gegliedert?: boolean;
  /** Am Ende des Formulars, z. B. die zugehörigen Buchungen (zugeklappt). */
  fuss?: ReactNode;
  /** Review 3: Zeile direkt unter dem Betrag, z. B. der frühere Betrag bei einer Änderung (Text aus dem Kern). */
  betragVorher?: string | null;
  /** Später nachgereichte Werte (z. B. von der KI): übernommen nur in Felder, die noch wie `start` sind. */
  ergaenzt?: Partial<VertragEingabe> | null;
}

const ARTEN: { wert: VertragArt; text: string }[] = [
  { wert: 'kredit', text: 'Kredit' },
  { wert: 'ratenkauf', text: 'Ratenkauf (auch 0 %)' },
  { wert: 'versicherung', text: 'Versicherung' },
  { wert: 'abo', text: 'Abo' },
  { wert: 'sonstiges', text: 'Sonstiger Vertrag' },
];

const EINHEITEN: { wert: Einheit; text: string }[] = [
  { wert: 'tage', text: 'Tage' },
  { wert: 'wochen', text: 'Wochen' },
  { wert: 'monate', text: 'Monate' },
];

export function VertragFormular({
  ansicht,
  start,
  onSchliessen,
  onGespeichert,
  onGeloescht,
  kopf,
  untertitel,
  merkmale,
  gegliedert = false,
  fuss,
  ergaenzt,
  betragVorher,
}: Eigenschaften) {
  const [e, setE] = useState<VertragEingabe>(start);

  // Nachgereichte Werte nur dort übernehmen, wo der Mensch noch nichts geändert hat.
  useEffect(() => {
    if (!ergaenzt) return;
    setE((jetzt) => {
      const neu = { ...jetzt };
      for (const [feld, wert] of Object.entries(ergaenzt) as [keyof VertragEingabe, unknown][]) {
        if (jetzt[feld] === start[feld]) (neu as Record<string, unknown>)[feld] = wert;
      }
      return neu;
    });
  }, [ergaenzt, start]);
  const [meldung, setMeldung] = useState<Rueckmeldung | null>(null);
  const [loeschen, setLoeschen] = useState(false);
  const formId = useId();
  const setze = (teil: Partial<VertragEingabe>) => setE({ ...e, ...teil });
  const mitTilgung = e.art === 'kredit' || e.art === 'ratenkauf';
  const neu = e.id === null;

  const speichern = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    ausfuehren('vertrag_speichern', { vertrag: e }, setMeldung, (id) => onGespeichert(id, e.name.trim()));
  };

  const text = (feld: keyof VertragEingabe, titel: string, platz = '', hilfe?: string, pflicht = false) => (
    <Feld titel={titel} hilfe={hilfe}>
      {(id) => (
        <input
          id={id}
          className="eingabe"
          value={e[feld] as string}
          placeholder={platz}
          required={pflicht}
          data-vertrag-feld={feld}
          onChange={(x) => setze({ [feld]: x.target.value } as Partial<VertragEingabe>)}
        />
      )}
    </Feld>
  );

  const datum = (feld: keyof VertragEingabe, titel: string, platz = 'TT.MM.JJJJ', hilfe?: string, pflicht = false) => (
    <Feld titel={titel} hilfe={hilfe}>
      {(id) => (
        <DatumFeld
          id={id}
          className="eingabe"
          wert={e[feld] as string}
          placeholder={platz}
          required={pflicht}
          data-vertrag-feld={feld}
          onWert={(wert) => setze({ [feld]: wert } as Partial<VertragEingabe>)}
        />
      )}
    </Feld>
  );

  const planWert = e.plan === 'vorhanden' ? String(e.planposten_id ?? '') : e.plan;

  /** Gegliedert: ein zugeklappter Abschnitt im Formular. */
  const abschnitt = (titel: string, inhalt: ReactNode, kennung: string) => (
    <Abschnitt flach titel={titel} merkmale={{ 'data-vertrag-abschnitt': kennung }}>
      <div className="vt-formular__abschnitt">{inhalt}</div>
    </Abschnitt>
  );

  // Review 3: Die Gruppe in der Liste ist dieselbe wie bei den Vertragsvorschlägen (Liste aus dem
  // Kern); leer = passend zur Art. So bleibt z. B. Miete unter „Wohnen und Energie“.
  const artUndKonto = (
    <div className="vt-formular__paar vt-formular__paar--drei">
      <Feld titel="Art">
        {(id) => (
          <select id={id} className="auswahl" value={e.art} onChange={(x) => setze({ art: x.target.value as VertragArt })}>
            {ARTEN.map((a) => (
              <option key={a.wert} value={a.wert}>
                {a.text}
              </option>
            ))}
          </select>
        )}
      </Feld>
      <Feld titel="Gruppe in der Liste">
        {(id) => (
          <select
            id={id}
            className="auswahl"
            value={e.gruppe ?? ''}
            onChange={(x) => setze({ gruppe: x.target.value })}
            data-vertrag-feld="gruppe"
          >
            {ansicht.gruppen_wahl.map((g) => (
              <option key={g.wert} value={g.wert}>
                {g.text}
              </option>
            ))}
          </select>
        )}
      </Feld>
      <Feld titel="Belastungskonto">
        {(id) => (
          <select id={id} className="auswahl" value={e.konto_id} onChange={(x) => setze({ konto_id: Number(x.target.value) })}>
            {ansicht.konten.map((k) => (
              <option key={k.id} value={k.id}>
                {k.name}
              </option>
            ))}
          </select>
        )}
      </Feld>
    </div>
  );

  const zahlung = (
    <>
      <div className="vt-formular__paar">
        <Feld titel={mitTilgung ? 'Rate in €' : 'Betrag je Zahlung in €'}>
          {(id) => (
            <>
              <input
                id={id}
                className="eingabe"
                value={e.rate}
                placeholder="0,00"
                required
                data-vertrag-feld="rate"
                aria-describedby={betragVorher && !mitTilgung ? `${id}-vorher` : undefined}
                onChange={(x) => setze({ rate: x.target.value })}
              />
              {betragVorher && !mitTilgung && (
                <span id={`${id}-vorher`} className="vt-hilfe vt-hilfe--vorher" data-vertrag-vorher>
                  {betragVorher}
                </span>
              )}
            </>
          )}
        </Feld>
        <Feld titel="Wie oft">
          {(id) => (
            <select id={id} className="auswahl" value={e.rhythmus} onChange={(x) => setze({ rhythmus: x.target.value as Rhythmus })}>
              {ansicht.rhythmen.map((r) => (
                <option key={r.wert} value={r.wert}>
                  {r.text}
                </option>
              ))}
            </select>
          )}
        </Feld>
      </div>
      <div className="vt-formular__paar">
        {datum('erste_faelligkeit', 'Erste Fälligkeit', 'TT.MM.JJJJ', undefined, true)}
        {datum('letzte_faelligkeit', 'Letzte Fälligkeit', 'leer = ohne Ende')}
      </div>
    </>
  );

  const tilgung = (
    <>
      <div className="vt-formular__paar">
        {text('darlehen', e.art === 'ratenkauf' ? 'Kaufpreis in €' : 'Darlehensbetrag in €', '0,00')}
        {text('zins', 'Sollzins im Jahr in %', '0 bei 0-%-Finanzierung')}
      </div>
      <div className="vt-formular__paar">
        {text('schlussrate', 'Schlussrate laut Vertrag in €', 'zum Prüfen')}
        {text('gebuehr', 'Gebühr je Rate in €', 'falls vereinbart')}
      </div>
      <div className="vt-formular__paar">
        {datum('bindung_bis', e.zins.trim() === '' || /^0([.,]0+)?$/.test(e.zins.trim()) ? '0 % gilt bis' : 'Zinsbindung bis', 'TT.MM.JJJJ')}
        {text('bindung_fundstelle', 'Fundstelle im Vertrag', 'z. B. § 3, Seite 1')}
      </div>
    </>
  );

  const laufzeit = (
    <>
      <div className="vt-formular__paar">
        {datum('laufzeit_bis', 'Läuft mindestens bis')}
        {text('verlaengerung_monate', 'Verlängert sich um (Monate)', 'z. B. 12')}
      </div>
      <div className="vt-formular__paar">
        {text('kuendigungsfrist_zahl', 'Kündigungsfrist', 'z. B. 3')}
        <Feld titel="Einheit">
          {(id) => (
            <select
              id={id}
              className="auswahl"
              value={e.kuendigungsfrist_einheit}
              onChange={(x) => setze({ kuendigungsfrist_einheit: x.target.value as Einheit })}
            >
              {EINHEITEN.map((a) => (
                <option key={a.wert} value={a.wert}>
                  {a.text}
                </option>
              ))}
            </select>
          )}
        </Feld>
      </div>
      {text('kuendigung_fundstelle', 'Fundstelle zur Kündigung', 'z. B. § 8, Seite 3')}
    </>
  );

  const monatsplan = (
    <Feld titel="Planposten" hilfe="Jeder Vertrag hat genau einen Planposten, damit Vorschau und Monatsblatt ihn kennen.">
      {(id) => (
        <select
          id={id}
          className="auswahl"
          value={planWert}
          onChange={(x) => {
            const wert = x.target.value;
            if (wert === 'neu' || wert === 'keiner') setze({ plan: wert, planposten_id: null });
            else setze({ plan: 'vorhanden', planposten_id: Number(wert) });
          }}
        >
          <option value="neu">Eigenen Planposten anlegen und mitführen</option>
          {ansicht.planposten.map((p) => (
            <option key={p.id} value={p.id}>
              Gehört zu: {p.name}
            </option>
          ))}
          <option value="keiner">Nicht im Monatsplan führen</option>
        </select>
      )}
    </Feld>
  );

  const erkennen = (
    <>
      {gegliedert && text('referenz', 'Vertrags- oder Kundennummer')}
      {text(
        'suchtext',
        'Erkennungstext',
        'Teil von Empfänger oder Verwendungszweck',
        'Leer genügt meist: Der Name des Anbieters, Mandat und Gläubiger-ID werden von selbst erkannt und gemerkt.',
      )}
      <div className="vt-formular__paar">
        {text('glaeubiger_id', 'Gläubiger-ID')}
        {text('mandatsreferenz', 'Mandatsreferenz')}
      </div>
      {text('gegen_iban', 'IBAN des Anbieters')}
    </>
  );

  const unterlagen = (
    <>
      <Feld titel="Anschrift des Anbieters">
        {(id) => (
          <textarea
            id={id}
            className="eingabe"
            rows={3}
            value={e.anbieter_anschrift}
            onChange={(x) => setze({ anbieter_anschrift: x.target.value })}
          />
        )}
      </Feld>
      {ansicht.dokumente.length > 0 && (
        <Feld titel="Dokument" hilfe="Vertrag oder Police aus dem Eingang – Fundstelle für Fristen.">
          {(id) => (
            <select
              id={id}
              className="auswahl"
              value={e.dokumente[0] ?? ''}
              onChange={(x) => setze({ dokumente: x.target.value === '' ? [] : [Number(x.target.value)] })}
            >
              <option value="">keines</option>
              {ansicht.dokumente.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.name}
                </option>
              ))}
            </select>
          )}
        </Feld>
      )}
      {text('notiz', 'Notiz')}
    </>
  );

  return (
    <Dialog
      titel={neu ? 'Neuer Vertrag' : e.name || 'Vertrag'}
      untertitel={untertitel ?? (neu ? 'Vertrag anlegen' : 'Vertrag bearbeiten')}
      merkmale={{ 'data-seitenpanel': '', ...merkmale }}
      onSchliessen={onSchliessen}
      fuss={
        <>
          {!neu && !loeschen && (
            <button type="button" className="knopf vt-fuss-links" onClick={() => setLoeschen(true)}>
              Vertrag löschen …
            </button>
          )}
          <button type="button" className="knopf" onClick={onSchliessen}>
            Abbrechen
          </button>
          <button type="submit" form={formId} className={`knopf ${loeschen ? 'knopf--dunkel' : 'knopf--haupt'}`}>
            Speichern
          </button>
        </>
      }
    >
      <form id={formId} className="vt-formular" onSubmit={speichern}>
        {kopf}
        <Meldung meldung={meldung} />
        {gegliedert ? (
          <>
            {text('name', 'Name', 'z. B. Autokredit', undefined, true)}
            {text('anbieter', 'Anbieter', 'z. B. Autobank Muster')}
            {artUndKonto}
            {zahlung}
            {abschnitt('Laufzeit und Kündigung', laufzeit, 'laufzeit')}
            {mitTilgung && abschnitt('Kredit und Tilgung', tilgung, 'tilgung')}
            {abschnitt('Vertragsnummer und Erkennen der Abbuchung', erkennen, 'erkennen')}
            {abschnitt('Monatsplan', monatsplan, 'monatsplan')}
            {abschnitt('Für Schreiben und Unterlagen', unterlagen, 'unterlagen')}
          </>
        ) : (
          <>
            {artUndKonto}
            {text('name', 'Name', 'z. B. Autokredit', undefined, true)}
            <div className="vt-formular__paar">
              {text('anbieter', 'Anbieter', 'z. B. Autobank Muster')}
              {text('referenz', 'Vertrags- oder Kundennummer')}
            </div>

            <h3 className="vt-formular__gruppe">Zahlung</h3>
            {zahlung}
            {!neu &&
              datum(
                'kondition_ab',
                'Rate, Zins und Gebühr gelten ab',
                'leer = bisherige Angaben ändern',
                'Mit Datum entsteht eine neue Kondition ab diesem Tag; die Zeit davor bleibt, wie sie war.',
              )}

            {mitTilgung && (
              <>
                <h3 className="vt-formular__gruppe">Kredit und Tilgung</h3>
                {tilgung}
              </>
            )}

            <h3 className="vt-formular__gruppe">Laufzeit und Kündigung</h3>
            {laufzeit}

            <h3 className="vt-formular__gruppe">Monatsplan</h3>
            {monatsplan}

            <h3 className="vt-formular__gruppe">Abbuchung erkennen</h3>
            {erkennen}

            <h3 className="vt-formular__gruppe">Für Schreiben und Unterlagen</h3>
            {unterlagen}
          </>
        )}
        {fuss}

        {!neu && loeschen && (
          <div className="hinweis hinweis--achtung" role="alertdialog" aria-label="Vertrag löschen">
            <div className="hinweis__titel">„{e.name}“ wirklich löschen?</div>
            <p>
              Tilgungsplan, Fristen und Zuordnungen gehen verloren, die Buchungen bleiben. Ist der Vertrag nur zu Ende,
              lieber „beendet“ setzen – dann bleibt er mit Historie stehen.
            </p>
            <div className="vt-knoepfe">
              <button
                type="button"
                className="knopf knopf--haupt"
                onClick={() =>
                  ausfuehren('vertrag_loeschen', { id: e.id ?? 0 }, setMeldung, () => {
                    onGeloescht?.(e.name.trim());
                    onSchliessen();
                  })
                }
              >
                Löschen
              </button>
              <button type="button" className="knopf" onClick={() => setLoeschen(false)}>
                Behalten
              </button>
            </div>
          </div>
        )}
      </form>
    </Dialog>
  );
}
