// Schritt 8 · J · Steuer-Jahresabschluss: Steuern › Jahresabschluss.
// Eine geführte Prüfliste je Steuerjahr über das, was es schon gibt (Steuermappen, Betriebe,
// Bescheinigungen, Übergabe an WISO) – keine zweite Rechnung und keine Steuer. Alle Texte, Stände
// und der Fortschritt kommen fertig aus dem Kern (kern::jahresabschluss). ?id=<Jahr> (Sprung aus
// „Zu erledigen“) öffnet ein bestimmtes Jahr.
import { useEffect, useId, useState, type FormEvent } from "react";
import { aufrufen, fehlertext } from "../api";
import { useAktion } from "../besitz/aktion";
import { FussSpeichern } from "../besitz/Fuss";
import { useGeladen } from "../plan/laden";
import { idAusAdresse, springen } from "../springen";
import { FallFormular } from "../steuermappe/FallFormular";
import "../steuermappe/steuermappe.css";
import { Abschnitt } from "../teile/Abschnitt";
import { Dialog } from "../teile/Dialog";
import { Hilfe } from "../teile/Hilfe";
import { ImKopf, kontextJahr, kontextSetzen } from "../teile/ImKopf";
import { Kennzahl } from "../teile/Kennzahl";
import { melden } from "../teile/Meldungen";
import { Rechenweg } from "../teile/Rechenweg";
import { Seitenpanel } from "../teile/Seitenpanel";
import type { Kennzahl as KennzahlDaten } from "../vertrag";
import type {
  BescheinigungEingabe,
  JahrGruppe,
  JahrKnopf,
  JahrPunkt,
  JahrSprung,
  JahresabschlussAnsicht,
  KiBescheinigungen,
} from "../vertrag/jahresabschluss";
import type { FallEingabe } from "../vertrag/steuermappe";
import "./jahresabschluss.css";
import { Hinweis, Hinweise } from "../teile/Hinweis";

/** Hat dieser Teil schon Inhalt? */
export const VERFUEGBAR = true;

type Panel =
  | { art: "fall"; eingabe: FallEingabe }
  | { art: "ergaenzen" }
  | { art: "ki"; ergebnis: KiBescheinigungen }
  | { art: "rechenweg"; kennzahl: KennzahlDaten }
  | null;

/** Jahr aus der Adresse, wenn sie wirklich hierher zeigt (?seite=steuern&reiter=jahresabschluss&id=2026). */
function jahrAusAdresse(): number | null {
  const adresse = new URLSearchParams(window.location.search);
  return adresse.get("seite") === "steuern" &&
    adresse.get("reiter") === "jahresabschluss"
    ? idAusAdresse()
    : null;
}

/** Springt zur Stelle, an der man den Punkt erledigt; Person und Jahr gelten dort gleich. */
function hinspringen(s: JahrSprung) {
  if (s.jahr !== null) kontextSetzen("jahr", String(s.jahr));
  if (s.person_id !== null) kontextSetzen("person", `person:${s.person_id}`);
  springen({ seite: s.seite, reiter: s.reiter, id: s.id, abschnitt: s.abschnitt });
}

const STAND_KLASSE: Record<JahrPunkt["stand"], string> = {
  erledigt: "ja-punkt--erledigt",
  offen: "ja-punkt--offen",
  wartet: "ja-punkt--wartet",
  entfaellt: "ja-punkt--entfaellt",
};

function PunktZeile({
  p,
  ansicht,
  laeuft,
  onHaken,
  onFall,
  onEntfernen,
  onRechenweg,
}: {
  p: JahrPunkt;
  ansicht: JahresabschlussAnsicht;
  laeuft: boolean;
  onHaken: (p: JahrPunkt, k: JahrKnopf) => void;
  onFall: (eingabe: FallEingabe) => void;
  onEntfernen: (p: JahrPunkt) => void;
  onRechenweg: (k: KennzahlDaten) => void;
}) {
  const aendern = !ansicht.nur_lesen;
  return (
    <li
      className={`ja-punkt ${STAND_KLASSE[p.stand]}`}
      data-ja-punkt={p.schluessel}
      data-stand={p.stand}
    >
      <span className="ja-punkt__zeichen" aria-hidden="true">
        {p.stand === "erledigt" ? "✓" : p.stand === "entfaellt" ? "–" : ""}
      </span>
      <div className="ja-punkt__inhalt">
        <div className="ja-punkt__kopf">
          <span className="ja-punkt__titel">{p.titel}</span>
          {p.von_der_ki && (
            <span
              className="ja-ki"
              title="Von der KI vorgeschlagen"
              data-von-der-ki
            >
              KI
              <span className="nur-vorlesen"> – von der KI vorgeschlagen</span>
            </span>
          )}
          <span className={`pille pille--${p.ton}`} data-stand-text>
            {p.stand_text}
          </span>
        </div>
        {p.text && <p className="ja-punkt__text">{p.text}</p>}
        {p.kennzahl && (
          <p className="ja-punkt__zahl">
            {p.kennzahl.titel}:{" "}
            <button
              type="button"
              className="ja-zahlknopf"
              aria-label={`${p.kennzahl.titel}: ${p.kennzahl.betrag.text} – Wie gerechnet?`}
              title="Wie gerechnet?"
              onClick={() => onRechenweg(p.kennzahl!)}
            >
              <span className="zahl" data-kennzahl={p.kennzahl.schluessel}>
                {p.kennzahl.betrag.text}
              </span>
            </button>
          </p>
        )}
      </div>
      <div className="ja-punkt__knoepfe">
        {aendern && p.vorlage && p.stand !== "entfaellt" && (
          <button
            type="button"
            className="knopf knopf--klein"
            disabled={laeuft}
            onClick={() => onFall(p.vorlage!)}
          >
            Erfassen …
          </button>
        )}
        {aendern &&
          p.knoepfe.map((k) => (
            <button
              key={k.wert}
              type="button"
              className="knopf knopf--klein"
              disabled={laeuft}
              onClick={() => onHaken(p, k)}
            >
              {k.text}
            </button>
          ))}
        {aendern && p.eigene_id !== null && (
          <button
            type="button"
            className="knopf knopf--klein"
            disabled={laeuft}
            onClick={() => onEntfernen(p)}
          >
            Entfernen
          </button>
        )}
        {p.sprung && (
          <button
            type="button"
            className="knopf knopf--klein knopf--text knopf--weiter"
            onClick={() => hinspringen(p.sprung!)}
          >
            {p.sprung.text} →
          </button>
        )}
      </div>
    </li>
  );
}

function Gruppe({
  g,
  offen,
  ansicht,
  laeuft,
  kiLaeuft,
  onHaken,
  onFall,
  onEntfernen,
  onRechenweg,
  onErgaenzen,
  onKi,
}: {
  g: JahrGruppe;
  offen: boolean;
  ansicht: JahresabschlussAnsicht;
  laeuft: boolean;
  kiLaeuft: boolean;
  onHaken: (p: JahrPunkt, k: JahrKnopf) => void;
  onFall: (eingabe: FallEingabe) => void;
  onEntfernen: (p: JahrPunkt) => void;
  onRechenweg: (k: KennzahlDaten) => void;
  onErgaenzen: () => void;
  onKi: () => void;
}) {
  const bescheinigungen = g.kennung === "bescheinigungen";
  return (
    <Abschnitt
      titel={g.titel}
      merken={`jahresabschluss.${g.kennung}`}
      offen={offen}
      status={
        <span
          className={`pille pille--${g.offen === 0 ? "gut" : "neutral"}`}
          data-gruppe-kurz
        >
          {g.kurz}
        </span>
      }
      aktionen={
        bescheinigungen && !ansicht.nur_lesen ? (
          <>
            {ansicht.ki_bereit && (
              <button
                type="button"
                className="knopf knopf--klein"
                disabled={kiLaeuft}
                onClick={onKi}
                data-ki-vorschlagen
              >
                {kiLaeuft ? "Die KI sucht …" : "Mit KI vorschlagen"}
              </button>
            )}
            <button
              type="button"
              className="knopf knopf--klein"
              onClick={onErgaenzen}
            >
              + Bescheinigung ergänzen
            </button>
          </>
        ) : undefined
      }
      merkmale={{ "aria-label": g.titel, "data-ja-gruppe": g.kennung }}
    >
      {g.punkte.length === 0 ? (
        <p className="ja-leer">{g.leer}</p>
      ) : (
        <ul className="ja-liste">
          {g.punkte.map((p) => (
            <PunktZeile
              key={p.schluessel}
              p={p}
              ansicht={ansicht}
              laeuft={laeuft}
              onHaken={onHaken}
              onFall={onFall}
              onEntfernen={onEntfernen}
              onRechenweg={onRechenweg}
            />
          ))}
        </ul>
      )}
    </Abschnitt>
  );
}

function ErgaenzenDialog({
  ansicht,
  onSchliessen,
}: {
  ansicht: JahresabschlussAnsicht;
  onSchliessen: () => void;
}) {
  const formId = useId();
  const titelId = useId();
  const ausstellerId = useId();
  const personId = useId();
  const grundId = useId();
  const aktion = useAktion();
  const [e, setE] = useState<BescheinigungEingabe>({
    jahr: ansicht.jahr,
    person_id: ansicht.personen[0]?.id ?? null,
    titel: "",
    aussteller: "",
    grund: "",
    quelle: "hand",
  });
  const speichern = async (ereignis: FormEvent) => {
    ereignis.preventDefault();
    const ok = await aktion.ausfuehren(() =>
      aufrufen("jahresabschluss_bescheinigung_aufnehmen", { eingabe: e }),
    );
    if (ok) {
      onSchliessen();
      melden(`„${e.titel.trim()}“ steht jetzt in der Liste.`);
    }
  };
  return (
    <Seitenpanel
      titel="Bescheinigung ergänzen"
      untertitel={`Jahresabschluss ${ansicht.jahr}`}
      onSchliessen={onSchliessen}
      fuss={
        <FussSpeichern
          formId={formId}
          onAbbrechen={onSchliessen}
          text="Aufnehmen"
        />
      }
    >
      <form
        id={formId}
        className="ja-formular"
        onSubmit={(x) => void speichern(x)}
        aria-label="Bescheinigung"
      >
        <div className="feld">
          <label htmlFor={titelId}>Welche Bescheinigung?</label>
          <input
            id={titelId}
            className="eingabe"
            value={e.titel}
            placeholder="z. B. Jahresbescheinigung der Kita"
            onChange={(x) => setE({ ...e, titel: x.target.value })}
          />
        </div>
        <div className="feld">
          <label htmlFor={ausstellerId}>Von wem?</label>
          <input
            id={ausstellerId}
            className="eingabe"
            value={e.aussteller}
            onChange={(x) => setE({ ...e, aussteller: x.target.value })}
          />
        </div>
        <div className="feld">
          <label htmlFor={personId}>Für wen?</label>
          <select
            id={personId}
            className="auswahl"
            value={e.person_id ?? ""}
            onChange={(x) =>
              setE({
                ...e,
                person_id:
                  x.target.value === "" ? null : Number(x.target.value),
              })
            }
          >
            {ansicht.personen.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
            <option value="">gemeinsam</option>
          </select>
        </div>
        <div className="feld">
          <label htmlFor={grundId}>Wofür (optional)</label>
          <input
            id={grundId}
            className="eingabe"
            value={e.grund}
            onChange={(x) => setE({ ...e, grund: x.target.value })}
          />
        </div>
        {aktion.fehler && (
          <div className="hinweis hinweis--fehler" role="alert">
            {aktion.fehler}
          </div>
        )}
      </form>
    </Seitenpanel>
  );
}

function KiDialog({
  ergebnis,
  onSchliessen,
}: {
  ergebnis: KiBescheinigungen;
  onSchliessen: () => void;
}) {
  const aktion = useAktion();
  const [aufgenommen, setAufgenommen] = useState<string[]>([]);
  return (
    <Dialog
      titel="Vorschläge der KI"
      untertitel={`Fehlende Bescheinigungen ${ergebnis.jahr}`}
      onSchliessen={onSchliessen}
      merkmale={{ "data-ki-bescheinigungen": "" }}
      fuss={
        <button type="button" className="knopf" onClick={onSchliessen}>
          Schließen
        </button>
      }
    >
      <div className="ja-dialog">
        <div className={`hinweis hinweis--${ergebnis.ton}`} role="status">
          {ergebnis.text}
        </div>
        {ergebnis.vorschlaege.length > 0 && (
          <ul className="ja-liste ja-liste--dialog">
            {ergebnis.vorschlaege.map((v) => {
              const schon = aufgenommen.includes(v.titel);
              return (
                <li
                  key={`${v.titel}·${v.aussteller}`}
                  className="ja-punkt"
                  data-ki-vorschlag
                >
                  <div className="ja-punkt__inhalt">
                    <div className="ja-punkt__kopf">
                      <span className="ja-punkt__titel">
                        {v.titel} · {v.aussteller}
                      </span>
                      <span className="pille pille--neutral">{v.person}</span>
                    </div>
                    {v.grund && <p className="ja-punkt__text">{v.grund}</p>}
                  </div>
                  <div className="ja-punkt__knoepfe">
                    <button
                      type="button"
                      className="knopf knopf--klein"
                      disabled={schon || aktion.laeuft}
                      onClick={() =>
                        void aktion
                          .ausfuehren(() =>
                            aufrufen(
                              "jahresabschluss_bescheinigung_aufnehmen",
                              {
                                eingabe: {
                                  jahr: ergebnis.jahr,
                                  person_id: v.person_id,
                                  titel: v.titel,
                                  aussteller: v.aussteller,
                                  grund: v.grund,
                                  quelle: "ki",
                                },
                              },
                            ),
                          )
                          .then((ok) => {
                            if (!ok) return;
                            setAufgenommen((alt) => [...alt, v.titel]);
                            melden(`„${v.titel}“ steht jetzt in der Liste.`);
                          })
                      }
                    >
                      {schon ? "Aufgenommen" : "In die Liste"}
                    </button>
                  </div>
                </li>
              );
            })}
          </ul>
        )}
        {aktion.fehler && (
          <div className="hinweis hinweis--fehler" role="alert">
            {aktion.fehler}
          </div>
        )}
        <p className="klein leise ja-ki-satz">
          Die KI sieht nur Namen von Verträgen, Konten und Betrieben, keine
          Beträge. Aufgenommen wird nur, was Sie wählen.
        </p>
      </div>
    </Dialog>
  );
}

export function Jahresabschluss() {
  const [jahr, setJahr] = useState<number | null>(
    () => jahrAusAdresse() ?? kontextJahr(),
  );
  const { daten } = useGeladen(
    () => aufrufen("jahresabschluss_ansicht", { jahr }),
    String(jahr),
    true,
  );
  const [panel, setPanel] = useState<Panel>(null);
  const [kiLaeuft, setKiLaeuft] = useState(false);
  const [kiFehler, setKiFehler] = useState<string | null>(null);
  const aktion = useAktion();
  const jahrId = useId();
  const formId = useId();

  // Ein gemerktes Jahr, das der Jahresabschluss nicht anbietet, gilt hier nicht.
  useEffect(() => {
    if (daten && jahr !== null && !daten.jahre.includes(jahr)) setJahr(null);
  }, [daten, jahr]);

  if (!daten) return null;

  const schliessen = () => setPanel(null);

  const haken = (p: JahrPunkt, k: JahrKnopf) =>
    void aktion
      .ausfuehren(() =>
        aufrufen("jahresabschluss_haken", {
          jahr: daten.jahr,
          schluessel: p.schluessel,
          wert: k.wert,
        }),
      )
      .then((ok) => {
        if (ok) melden(`„${p.titel}“: ${k.text}.`);
      });

  const entfernen = (p: JahrPunkt) =>
    void aktion
      .ausfuehren(() =>
        aufrufen("jahresabschluss_bescheinigung_entfernen", {
          id: p.eigene_id!,
        }),
      )
      .then((ok) => {
        if (ok) melden(`„${p.titel}“ ist nicht mehr in der Liste.`);
      });

  const kiFragen = async () => {
    setKiLaeuft(true);
    setKiFehler(null);
    try {
      const ergebnis = await aufrufen("jahresabschluss_ki_vorschlagen", {
        jahr: daten.jahr,
      });
      setPanel({ art: "ki", ergebnis });
    } catch (grund) {
      setKiFehler(fehlertext(grund));
    } finally {
      setKiLaeuft(false);
    }
  };

  const ersteOffene = daten.gruppen.find((g) => g.offen > 0)?.kennung;

  return (
    <div className="ja-seite">
      <ImKopf>
        <label htmlFor={jahrId}>
          <span className="v5-kopftext">Jahr</span>
          <select
            id={jahrId}
            className="auswahl"
            value={daten.jahr}
            onChange={(x) => {
              setPanel(null);
              setJahr(Number(x.target.value));
              kontextSetzen("jahr", x.target.value);
            }}
          >
            {daten.jahre.map((j) => (
              <option key={j} value={j}>
                {j}
              </option>
            ))}
          </select>
        </label>
      </ImKopf>

      <div className="kennzahlen ja-kennzahlen">
        <Kennzahl
          titel={`Jahresabschluss ${daten.jahr}`}
          wert={daten.fortschritt.text}
          schluessel={daten.fortschritt.schluessel}
          untertitel={
            <>
              <span
                className="ja-balken"
                role="progressbar"
                aria-label="Erledigt"
                aria-valuemin={0}
                aria-valuemax={100}
                aria-valuenow={daten.fortschritt.prozent}
                aria-valuetext={daten.fortschritt.unter}
              >
                <span
                  className="ja-balken__fuellung"
                  style={{ width: `${daten.fortschritt.prozent}%` }}
                />
              </span>
              <span data-fortschritt-unter>{daten.fortschritt.unter}</span>
            </>
          }
          hilfe="Anteil der erledigten Punkte. „Nicht nötig“ und Punkte, die nicht gelten, zählen nicht mit. Es wird keine Steuer berechnet."
          ton={daten.fortschritt.prozent === 100 ? "gut" : undefined}
        />
        <Kennzahl
          titel="Abgabe der Steuererklärung bis"
          wert={daten.frist.text}
          untertitel={
            <>
              <span
                className={
                  daten.frist.ton === "achtung" ? "ja-achtung" : undefined
                }
                data-frist-unter
              >
                {daten.frist.unter}
              </span>
              {daten.frist.hinweis && (
                <span className="ja-frist-hinweis">{daten.frist.hinweis}</span>
              )}
            </>
          }
          hilfe={daten.frist.erklaerung}
        />
      </div>

      {/* Schritt 10 · A: zwei Hinweise in einer Zeile („1 weiterer Hinweis“), beide ausblendbar. */}
      <Hinweise>
        {daten.laufend && (
          <Hinweis kennung="jahresabschluss.jahr_laeuft" merkmale={{ "data-laufend": "" }}>
            {daten.laufend}
          </Hinweis>
        )}
        <Hinweis kennung="jahresabschluss.keine_steuer" merkmale={{ "data-keine-steuer": "" }}>
          {daten.keine_steuer}
        </Hinweis>
      </Hinweise>
      <p className="klein leise ja-keine-steuer">
        So arbeitet die Liste{" "}
        <Hilfe titel="Jahresabschluss">
          Jeder Punkt liest seinen Stand aus Steuermappe, Betrieben, Verträgen,
          Plan und Konten. Was das Programm nicht sehen kann (eine Bescheinigung
          liegt auf Papier vor, die Erklärung ist abgegeben), haken Sie selbst
          ab. „→“ führt zur Stelle, an der sich ein Punkt erledigen lässt. Ab
          Januar erinnert „Zu erledigen“ an das Vorjahr.
        </Hilfe>
      </p>
      {(aktion.fehler || kiFehler) && (
        <div className="hinweis hinweis--fehler" role="alert">
          {aktion.fehler ?? kiFehler}
        </div>
      )}

      <div className="ja-gruppen">
        {daten.gruppen.map((g) => (
          <Gruppe
            key={`${daten.jahr}:${g.kennung}`}
            g={g}
            offen={g.kennung === ersteOffene}
            ansicht={daten}
            laeuft={aktion.laeuft}
            kiLaeuft={kiLaeuft}
            onHaken={haken}
            onFall={(eingabe) => setPanel({ art: "fall", eingabe })}
            onEntfernen={entfernen}
            onRechenweg={(kennzahl) => setPanel({ art: "rechenweg", kennzahl })}
            onErgaenzen={() => setPanel({ art: "ergaenzen" })}
            onKi={() => void kiFragen()}
          />
        ))}
      </div>

      <section className="karte ja-schluss" aria-label="Zum Schluss">
        <p>
          Wenn alles beisammen ist: Übergabe an WISO erstellen – Tabellen,
          Anleitung und Belege als ZIP. WISO kann sie nicht direkt einlesen;
          eingetragen und abgegeben wird dort.
        </p>
        <button
          type="button"
          className="knopf knopf--haupt"
          onClick={() => hinspringen(daten.uebergabe)}
          data-uebergabe-sprung
        >
          {daten.uebergabe.text} →
        </button>
      </section>

      {panel?.art === "fall" && (
        <Seitenpanel
          titel="Bescheinigung erfassen"
          untertitel="Fall in der Steuermappe"
          onSchliessen={schliessen}
          fuss={<FussSpeichern formId={formId} onAbbrechen={schliessen} />}
        >
          <FallFormular
            start={panel.eingabe}
            personen={daten.personen}
            arten={daten.arten}
            formId={formId}
            onFertig={() => {
              schliessen();
              melden("Bescheinigung in der Steuermappe erfasst.");
            }}
          />
        </Seitenpanel>
      )}
      {panel?.art === "ergaenzen" && (
        <ErgaenzenDialog ansicht={daten} onSchliessen={schliessen} />
      )}
      {panel?.art === "ki" && (
        <KiDialog ergebnis={panel.ergebnis} onSchliessen={schliessen} />
      )}
      {panel?.art === "rechenweg" && (
        <Seitenpanel
          titel={`${panel.kennzahl.titel} – wie gerechnet?`}
          onSchliessen={schliessen}
        >
          <div className="seitenpanel__gross">
            <span className="kennzahl__titel">
              {panel.kennzahl.untertitel ?? "Ergebnis"}
            </span>
            <span
              className="kennzahl__wert zahl"
              data-kennzahl={panel.kennzahl.schluessel}
            >
              {panel.kennzahl.betrag.text}
            </span>
          </div>
          <Rechenweg
            zeilen={panel.kennzahl.rechenweg}
            ergebnisTitel={panel.kennzahl.titel}
            ergebnis={panel.kennzahl.betrag}
            schluessel={panel.kennzahl.schluessel}
          />
        </Seitenpanel>
      )}
    </div>
  );
}
