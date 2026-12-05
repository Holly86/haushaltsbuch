import { useId, useState, type FormEvent, type ReactNode } from 'react';
import { aufrufen, fehlertext } from '../api';
import { FussSpeichern } from '../besitz/Fuss';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Aenderung, KategorienAnsicht, RegelZeile } from '../vertrag/buchungen';
import { Rueckfrage } from './Rueckfrage';

interface Eigenschaften {
  /** null = neue Regel. */
  regel: RegelZeile | null;
  ansicht: KategorienAnsicht;
  onSchliessen: () => void;
  onGeaendert: (antwort: Aenderung<KategorienAnsicht>, schliessen?: boolean) => void;
  /** Schritt 8 · A: Vorbelegung für eine neue Regel (z. B. vom Assistenten); `regel` ist dann null. */
  vorlage?: { art: string; muster: string; kategorie_id: number | null };
  /** Schritt 8 · A: Über dem Formular, z. B. wie viele Buchungen passen. */
  kopf?: ReactNode;
}

const MUSTER_NAME: Record<string, string> = {
  stichwort: 'Wort im Text',
  gegenpartei: 'Gegenpartei',
  iban: 'IBAN der Gegenseite',
};

/**
 * Regel anlegen, ändern oder löschen. Review 4: Fußleiste wie die übrigen Formulare – „Abbrechen“ und
 * „Speichern“ als einziger roter Knopf rechts, „Löschen“ links.
 */
export function RegelPanel({ regel, ansicht, onSchliessen, onGeaendert, vorlage, kopf }: Eigenschaften) {
  const formId = useId();
  const [art, setArt] = useState<string>(regel?.art ?? vorlage?.art ?? 'gegenpartei');
  const [muster, setMuster] = useState(regel?.muster ?? vorlage?.muster ?? '');
  const [kategorie, setKategorie] = useState(
    regel ? String(regel.kategorie_id) : vorlage?.kategorie_id != null ? String(vorlage.kategorie_id) : '',
  );
  const [vorrang, setVorrang] = useState(regel ? String(regel.vorrang) : '0');
  const [fehler, setFehler] = useState<string | null>(null);
  const [beschaeftigt, setBeschaeftigt] = useState(false);
  const [loeschenFragen, setLoeschenFragen] = useState(false);

  async function ausfuehren(arbeit: () => Promise<Aenderung<KategorienAnsicht>>) {
    setBeschaeftigt(true);
    setFehler(null);
    try {
      onGeaendert(await arbeit(), true);
    } catch (grund) {
      setFehler(fehlertext(grund));
    } finally {
      setBeschaeftigt(false);
    }
  }

  const speichern = (e: FormEvent) => {
    e.preventDefault();
    void ausfuehren(() =>
      aufrufen('regel_speichern', {
        regel: {
          id: regel?.id ?? null,
          art,
          muster,
          kategorie: kategorie === '' ? null : Number(kategorie),
          vorrang,
        },
      }),
    );
  };

  return (
    <Seitenpanel
      titel={regel ? 'Regel ändern' : 'Neue Regel'}
      onSchliessen={onSchliessen}
      schwebend
      fuss={
        <FussSpeichern
          formId={formId}
          onAbbrechen={onSchliessen}
          aus={beschaeftigt}
          links={
            regel && (
              <button type="button" className="knopf" disabled={beschaeftigt} onClick={() => setLoeschenFragen(true)}>
                Löschen
              </button>
            )
          }
        />
      }
    >
      <form id={formId} className="bu-formular" onSubmit={speichern} aria-label="Regel">
        {kopf}
        <label className="bu-filter__feld">
          Wenn
          <select className="auswahl" value={art} onChange={(e) => setArt(e.target.value)}>
            {ansicht.regel_arten.map((a) => (
              <option key={a.wert} value={a.wert}>
                {a.text}
              </option>
            ))}
          </select>
        </label>
        <label className="bu-filter__feld">
          {MUSTER_NAME[art] ?? 'Muster'}
          <input className="eingabe" value={muster} onChange={(e) => setMuster(e.target.value)} autoFocus />
        </label>
        <label className="bu-filter__feld">
          dann Kategorie
          <select className="auswahl" value={kategorie} onChange={(e) => setKategorie(e.target.value)}>
            <option value="">bitte wählen</option>
            {ansicht.kategorie_auswahl.map((k) => (
              <option key={k.wert} value={k.wert}>
                {k.text}
              </option>
            ))}
          </select>
        </label>
        <label className="bu-filter__feld">
          Vorrang (höher gewinnt)
          <input
            className="eingabe zahl"
            inputMode="numeric"
            value={vorrang}
            onChange={(e) => setVorrang(e.target.value)}
          />
        </label>
        {regel && (
          <p className="klein leise">
            {regel.treffer_text} · {regel.herkunft_text}
          </p>
        )}
        {fehler && (
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        )}
        <p className="klein leise">
          Von Hand zugeordnete Buchungen ändert eine Regel nie. Neue und noch nicht zugeordnete Buchungen bekommen die
          Kategorie sofort.
        </p>
      </form>
      {loeschenFragen && regel && (
        <Rueckfrage
          titel="Regel löschen?"
          text={`„${regel.art_text} ${regel.muster}“ wird gelöscht. Schon zugeordnete Buchungen behalten ihre Kategorie.`}
          ja="Löschen"
          onNein={() => setLoeschenFragen(false)}
          onJa={() => {
            setLoeschenFragen(false);
            void ausfuehren(() => aufrufen('regel_loeschen', { id: regel.id }));
          }}
        />
      )}
    </Seitenpanel>
  );
}
