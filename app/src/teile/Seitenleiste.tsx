// Dunkle Leiste links (Vorlage KITTEN): Menügruppen in Großbuchstaben, auf- und zuklappbar,
// darin die Unterseiten. Die Gruppe der offenen Seite klappt von selbst auf; die anderen merken
// sich ihren Zustand auf diesem PC. Im schmalen Fenster liegt die Leiste über der Seite und
// öffnet über ☰ in der Kopfleiste.
// Schritt 6 (R4): Standard „nur die Gruppe der offenen Seite aufgeklappt“ (Haushaltsmenü ›
// Darstellung, je PC); nach einem Mausklick bleibt kein Fokusrahmen auf dem Leistenknopf stehen.
import { useEffect, useState, type MouseEvent } from 'react';
import { useAnsicht } from '../ansicht';
import '../aufgaben/aufgaben.css';
import { HILFE, HILFE_SYMBOL, MENUE, teilKennung, type Menuegruppe, type Seite, type Unterseite } from '../bereiche';
import type { Zustand } from '../vertrag';
import { useOberflaeche } from './Oberflaeche';
import { Symbol } from './Symbol';

interface Eigenschaften {
  zustand: Zustand;
  seite: Seite;
  /** Teil der Seite aus der Adresse (z. B. „buchungen“). */
  teil: string | null;
  onUnterseite: (ziel: Unterseite) => void;
  /** Schmales Fenster: Leiste liegt über der Seite. */
  ueberlagert: boolean;
  onSchliessen: () => void;
}

const GRUPPE = 'hhb-gruppe:';
const EINE_GRUPPE = 'hhb-leiste-eine-gruppe';
const EINE_GRUPPE_EREIGNIS = 'hhb-leiste-eine-gruppe';

/** Nur die Gruppe der offenen Seite aufgeklappt? Standard: ja. Gilt je PC (Browser-Speicher). */
export function nurEineGruppeLesen(): boolean {
  try {
    return window.localStorage.getItem(EINE_GRUPPE) !== '0';
  } catch {
    return true;
  }
}

/** Merkt die Wahl auf diesem PC und gibt sie sofort an die Leiste weiter. false = ließ sich nicht merken. */
export function nurEineGruppeSetzen(an: boolean): boolean {
  let gemerkt = true;
  try {
    window.localStorage.setItem(EINE_GRUPPE, an ? '1' : '0');
  } catch {
    gemerkt = false;
  }
  window.dispatchEvent(new CustomEvent<boolean>(EINE_GRUPPE_EREIGNIS, { detail: an }));
  return gemerkt;
}

/** Gruppe, zu der die offene Seite gehört (ohne die immer offene Gruppe Überblick). */
function gruppeDerSeite(seite: Seite): Menuegruppe | undefined {
  return MENUE.find((g) => !g.immerOffen && g.unterseiten.some((x) => x.seite === seite));
}

/**
 * Nach einem Mausklick soll kein Fokusrahmen auf dem Knopf stehen bleiben (WebView2 zeigt ihn
 * sonst nach dem Seitenwechsel). Mit der Tastatur (detail 0) bleibt der Fokus, wo er ist.
 */
function nachMausklickLoesen(ereignis: MouseEvent<HTMLButtonElement>) {
  if (ereignis.detail > 0) ereignis.currentTarget.blur();
}

function gruppeGemerkt(kennung: string): boolean | null {
  try {
    const wert = window.localStorage.getItem(GRUPPE + kennung);
    return wert === null ? null : wert === '1';
  } catch {
    return null;
  }
}

/** Ist diese Unterseite gerade offen? Ohne Teil in der Adresse gilt der erste Teil der Seite. */
function istAktiv(ziel: Unterseite, seite: Seite, teil: string | null): boolean {
  if (ziel.seite !== seite) return false;
  if (ziel.teil === null) return true;
  if (teil === null) {
    const ersteDerSeite = [...MENUE.flatMap((g) => g.unterseiten)].find((x) => x.seite === seite);
    return ersteDerSeite === ziel;
  }
  return teilKennung(ziel.teil) === teil;
}

export function Seitenleiste({ zustand, seite, teil, onUnterseite, ueberlagert, onSchliessen }: Eigenschaften) {
  // Zähler offener Aufgaben bei „Start“; rot nur, wenn wichtige dabei sind.
  const aufgaben = useAnsicht('zu_erledigen_ansicht').daten;
  const offen = aufgaben?.anzahl ?? 0;
  // Schritt 10 · A: Unterseiten ausgeblendeter Module fehlen; eine Gruppe ohne Unterseiten auch.
  const oberflaeche = useOberflaeche();
  const menue = MENUE.map((g) => ({ ...g, unterseiten: g.unterseiten.filter((x) => !oberflaeche.unterseiteAus(x)) })).filter(
    (g) => g.unterseiten.length > 0,
  );

  const [eineGruppe, setEineGruppe] = useState(nurEineGruppeLesen);
  const [auf, setAuf] = useState<Record<string, boolean>>(() =>
    Object.fromEntries(
      MENUE.map((g) => [g.kennung, nurEineGruppeLesen() ? g === gruppeDerSeite(seite) : (gruppeGemerkt(g.kennung) ?? false)]),
    ),
  );

  // Die Wahl im Dialog Darstellung gilt sofort.
  useEffect(() => {
    const neu = (ereignis: Event) => setEineGruppe((ereignis as CustomEvent<boolean>).detail);
    window.addEventListener(EINE_GRUPPE_EREIGNIS, neu);
    return () => window.removeEventListener(EINE_GRUPPE_EREIGNIS, neu);
  }, []);

  // Wechselt man in eine Gruppe (auch per Sprung „→“), klappt sie auf. Mit „nur eine Gruppe“
  // klappen dabei alle anderen zu (auch die, die man zwischendurch zum Nachsehen geöffnet hat).
  useEffect(() => {
    const ziel = gruppeDerSeite(seite);
    if (eineGruppe) {
      setAuf(Object.fromEntries(MENUE.map((g) => [g.kennung, g === ziel])));
    } else if (ziel) {
      setAuf((alt) => (alt[ziel.kennung] ? alt : { ...alt, [ziel.kennung]: true }));
    }
  }, [seite, teil, eineGruppe]);

  const gruppeUmschalten = (kennung: string, neu: boolean) => {
    setAuf((alt) => ({ ...alt, [kennung]: neu }));
    try {
      window.localStorage.setItem(GRUPPE + kennung, neu ? '1' : '0');
    } catch {
      // ohne Speicher nur bis zum nächsten Start
    }
  };

  const unterKnopf = (ziel: Unterseite, symbol?: string) => {
    const zaehler = ziel.seite === 'start' && offen > 0;
    const name = zaehler ? `${ziel.titel} – ${offen} offen` : ziel.titel;
    return (
      <button
        key={`${ziel.seite}:${ziel.teil ?? ''}`}
        type="button"
        className={`leiste__knopf${symbol ? '' : ' leiste__knopf--unter'}`}
        aria-label={name}
        aria-current={istAktiv(ziel, seite, teil) ? 'page' : undefined}
        data-unterseite={`${ziel.seite}:${ziel.teil ? teilKennung(ziel.teil) : ''}`}
        onClick={(ereignis) => {
          nachMausklickLoesen(ereignis);
          onUnterseite(ziel);
        }}
      >
        {symbol && <Symbol weg={symbol} />}
        <span className="leiste__text">{ziel.titel}</span>
        {zaehler && (
          <span
            className={`leiste__zaehler${aufgaben && aufgaben.wichtige > 0 ? ' leiste__zaehler--achtung' : ''}`}
            aria-hidden="true"
            data-zaehler="start"
          >
            {offen}
          </span>
        )}
      </button>
    );
  };

  const gruppe = (g: Menuegruppe) => {
    if (g.immerOffen) {
      const symbole: Record<string, string> = {
        start: g.symbol,
        eingang: 'M3 13h5l2 3h4l2-3h5M5 5h14l2 8v6H3v-6z',
        // Schritt 7 · A: Diagramm (Ring mit Segment)
        auswertungen: 'M12 3a9 9 0 1 0 9 9h-9zM15 3.5A9 9 0 0 1 20.5 9H15z',
      };
      return (
        <div key={g.kennung} className="leiste__gruppe">
          <div className="leiste__gruppenname">{g.titel}</div>
          <div className="leiste__liste">{g.unterseiten.map((x) => unterKnopf(x, symbole[x.seite]))}</div>
        </div>
      );
    }
    const enthaeltAktive = g.unterseiten.some((x) => x.seite === seite);
    const istAuf = auf[g.kennung] ?? false;
    const listeId = `leiste-gruppe-${g.kennung}`;
    return (
      <div key={g.kennung} className={`leiste__gruppe${enthaeltAktive ? ' leiste__gruppe--aktiv' : ''}`}>
        <button
          type="button"
          className="leiste__knopf leiste__gruppenknopf"
          aria-expanded={istAuf}
          aria-controls={listeId}
          onClick={(ereignis) => {
            nachMausklickLoesen(ereignis);
            gruppeUmschalten(g.kennung, !istAuf);
          }}
          data-gruppe={g.kennung}
        >
          <Symbol weg={g.symbol} />
          <span className="leiste__text">{g.titel}</span>
          <span className="leiste__pfeil" aria-hidden="true">
            ▸
          </span>
        </button>
        <div id={listeId} className="leiste__liste leiste__liste--unter" hidden={!istAuf}>
          {g.unterseiten.map((x) => unterKnopf(x))}
        </div>
      </div>
    );
  };

  return (
    <>
      {ueberlagert && <div className="leiste-schleier" aria-hidden="true" onClick={onSchliessen} />}
      <nav className={`leiste${ueberlagert ? ' leiste--ueberlagert' : ''}`} aria-label="Bereiche">
        {menue.map(gruppe)}
        <div className="leiste__luft" />
        <div className="leiste__liste">{unterKnopf(HILFE, HILFE_SYMBOL)}</div>
        <div className="leiste__fuss">
          {zustand.nur_lesen ? 'Nur zum Ansehen geöffnet' : 'Geöffnet an diesem PC – für andere gesperrt'}
        </div>
      </nav>
    </>
  );
}
