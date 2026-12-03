//! Schritt 7 · K: Eingebautes Händlerwissen – ohne KI.
//!
//! Viele Buchungen sind eindeutig, sobald man den Händler kennt: „WESTFALEN.TANKSTELLE/ORT · VISA
//! Debitkartenumsatz vom 12.11.2026“ ist Tanken, „REWE SAGT DANKE 4711“ ist Supermarkt. Dieses
//! Modul kennt gängige Händler, Marken und Wörter je Standard-Kategorie und ordnet damit zu, was
//! weder eine eigene Regel noch die Umbuchungserkennung erfasst hat (Reihenfolge: eigene Regeln →
//! Umbuchung → Händlerwissen → KI). Herkunft „haendler“: Eine spätere Regel des Menschen darf es
//! ersetzen, eine Änderung von Hand sowieso.
//!
//! Robust gegen Kartenzahlungs-Schreibweisen: Punkte, Schrägstriche, Bindestriche, angehängte
//! Filialnummern („REWE1234“), Großbuchstaben und Umlaute in beiden Schreibweisen („BAECKEREI“).
//! Steht der Händler in der Gegenpartei, gilt er vor einem Wort im Verwendungszweck (dort steht bei
//! PayPal oder Klarna der eigentliche Händler). Bei mehreren Treffern gewinnt das genauere Muster
//! („ALDI TALK“ vor „ALDI“, „AMAZON PRIME“ vor „AMAZON“).
//!
//! Marken- und Händlernamen sind keine persönlichen Daten (docs/PLAN-SCHRITT-7.md).

use super::{Herkunft, Umsatz, kategorie_schreiben, umsaetze_mit_ids};
use crate::geld::Cent;
use crate::{Ergebnis, Haushalt, einstellungen};
use std::collections::HashMap;

/// Einstellung: Händlerwissen verwenden (ja/nein).
pub const EINSTELLUNG: &str = "kategorien.haendlerwissen";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Richtung {
    Ausgabe,
    Einnahme,
}
use Richtung::{Ausgabe, Einnahme};

/// Ein Eintrag: Standard-Kategorie (Kennung), Art in Worten, Richtung, Muster.
///
/// Muster: Wörter mit Leerzeichen; jedes Wort muss ein ganzes Wort im Text sein, außer es endet auf
/// `*` (Wortanfang) oder steht zwischen `*…*` (Wortteil). Mehrere Wörter müssen hintereinander stehen.
struct Eintrag {
    kennung: &'static str,
    art: &'static str,
    richtung: Richtung,
    muster: &'static [&'static str],
}

const fn e(
    kennung: &'static str,
    art: &'static str,
    richtung: Richtung,
    muster: &'static [&'static str],
) -> Eintrag {
    Eintrag {
        kennung,
        art,
        richtung,
        muster,
    }
}

const WISSEN: &[Eintrag] = &[
    // ── Tanken und Laden ──
    e(
        "mobilitaet.tanken",
        "Tankstelle",
        Ausgabe,
        &[
            "*tankstell*",
            "tankcenter",
            "tankstop",
            "autohof",
            "aral",
            "shell",
            "esso",
            "jet",
            "totalenergies",
            "total station",
            "total tankstelle",
            "avia",
            "agip",
            "eni station",
            "orlen",
            "star tankstelle",
            // „Westfalen“ allein ist auch Bank, Stromversorger, Zeitung: nur mit Zusatz.
            "westfalen ag",
            "westfalen station",
            "westfalen tank*",
            "bft",
            "hem",
            "tamoil",
            "q1",
            "raiffeisen tank*",
            "classic tank*",
            "markant tank*",
            "score tank*",
            "sprint tank*",
            "calpam",
            "ionity",
            "enbw mobility",
            "ladesaeule*",
            "ladestrom",
            "ladestation",
            "supercharger",
            "allego",
            "fastned",
            "ewe go",
            "maingau autostrom",
            "plugsurfing",
            "chargepoint",
            "shell recharge",
            "aral pulse",
        ],
    ),
    // ── Lebensmittel ──
    e(
        "lebensmittel.supermarkt",
        "Supermarkt",
        Ausgabe,
        &[
            "*supermarkt*",
            "rewe",
            "edeka",
            "e center",
            "aldi",
            "lidl",
            "penny",
            "netto",
            "netto marken*",
            "netto filiale",
            "kaufland",
            "real",
            "norma",
            "tegut",
            "globus",
            "marktkauf",
            "nah gut",
            "hit",
            "famila",
            "combi",
            "denns",
            "alnatura",
            "bio company",
            "biomarkt",
            "buenting",
            "jibi",
            "markant",
            "nahkauf",
            "wasgau",
            "v markt",
            "konsum",
            "sky markt",
            "cap markt",
            "frischemarkt",
            "lebensmittel*",
            "getraenkemarkt",
            "getraenke",
            "trinkgut",
            "fruehlingsmarkt",
            "flaschenpost",
            "picnic",
            "knuspr",
            "rewe lieferservice",
        ],
    ),
    e(
        "lebensmittel.baecker_markt",
        "Bäckerei oder Markt",
        Ausgabe,
        &[
            "*baeckerei*",
            "*backhaus*",
            "*backstube*",
            "*konditorei*",
            "*metzgerei*",
            "*fleischerei*",
            "baecker",
            "backwerk",
            "kamps",
            "steinecke",
            "ditsch",
            "le crobag",
            "wochenmarkt",
            "hofladen",
            "*brotzeit*",
        ],
    ),
    // ── Haushalt ──
    e(
        "haushalt.drogerie",
        "Drogerie",
        Ausgabe,
        &[
            "*drogerie*",
            "dm",
            "dm markt",
            "rossmann",
            "budni",
            "mueller handels*",
            "mueller drogerie*",
        ],
    ),
    e(
        "haushalt.haushaltswaren",
        "Kaufhaus oder Elektronik",
        Ausgabe,
        &[
            "tedi",
            "action",
            "nanu nana",
            "woolworth",
            "tchibo",
            "kodi",
            "thomas philipps",
            "mediamarkt",
            "media markt",
            "saturn",
            "cyberport",
            "notebooksbilliger",
            "conrad electronic",
            "expert",
            "euronics",
            "*haushaltswaren*",
        ],
    ),
    e(
        "haushalt",
        "Versandhandel",
        Ausgabe,
        &[
            "amazon",
            "amzn",
            "amazon mktp*",
            "otto gmbh",
            "otto versand",
            "otto de",
            "ebay",
            "temu",
            "shein",
            "aliexpress",
            "wish",
            "galaxus",
        ],
    ),
    // ── Wohnen ──
    e(
        "wohnen.reparatur",
        "Baumarkt",
        Ausgabe,
        &[
            "*baumarkt*",
            "obi",
            "hornbach",
            "bauhaus",
            "toom",
            "hagebau",
            "hellweg",
            "globus baumarkt",
            "bauking",
            "raiffeisen markt",
        ],
    ),
    e(
        "wohnen.einrichtung",
        "Möbel",
        Ausgabe,
        &[
            "ikea",
            "poco",
            "roller",
            "xxxlutz",
            "hoeffner",
            "porta moebel",
            "segmueller",
            "*moebel*",
            "jysk",
            "home24",
            "westwing",
            "dehner",
            "*gartencenter*",
        ],
    ),
    e(
        "wohnen.miete",
        "Miete",
        Ausgabe,
        &[
            "miete",
            "kaltmiete",
            "warmmiete",
            "mietzahlung",
            "wohnungsmiete",
            "*hausverwaltung*",
            "vonovia",
            "leg wohnen",
            "*wohnungsbau*",
            "*wohnungsgenossenschaft*",
        ],
    ),
    e(
        "wohnen.nebenkosten",
        "Nebenkosten",
        Ausgabe,
        &[
            "nebenkosten*",
            "betriebskosten*",
            "hausgeld",
            "grundsteuer",
            "abfallgebuehr*",
            "muellgebuehr*",
            "schornsteinfeger",
        ],
    ),
    // ── Energie ──
    e(
        "energie.strom",
        "Strom",
        Ausgabe,
        &[
            "strom",
            "stromabschlag",
            "*stromrechnung*",
            "eon",
            "e on",
            "vattenfall",
            "enbw",
            "rwe",
            "eprimo",
            "yello",
            "lichtblick",
            "naturstrom",
            "tibber",
            "ostrom",
            "polarstern",
            "stromio",
            "gruenwelt",
            "*stromversorg*",
        ],
    ),
    e(
        "energie.heizung",
        "Gas oder Heizung",
        Ausgabe,
        &[
            "gasag",
            "gas abschlag",
            "gasabschlag",
            "heizoel",
            "fernwaerme",
            "*heizkosten*",
        ],
    ),
    e(
        "energie.wasser",
        "Wasser",
        Ausgabe,
        &[
            "*wasserversorgung*",
            "*wasserwerk*",
            "*wasserverband*",
            "*abwasser*",
            "wassergeld",
            "trinkwasser",
        ],
    ),
    e(
        "energie",
        "Stadtwerke oder Energie",
        Ausgabe,
        &[
            "stadtwerke",
            "*stadtwerk*",
            "mainova",
            "entega",
            "swm",
            "rheinenergie",
            "drewag",
            "enercity",
            "*energieversorg*",
            "*energie ag",
            "*energie gmbh",
        ],
    ),
    // ── Mobilität ──
    e(
        "mobilitaet.bus_bahn",
        "Bus und Bahn",
        Ausgabe,
        &[
            "db vertrieb",
            "db fernverkehr",
            "db regio",
            "deutsche bahn",
            "db bahn",
            "bahn de",
            "db",
            "flixbus",
            "flixtrain",
            "bvg",
            "hvv",
            "mvv",
            "mvg",
            "rmv",
            "vrr",
            "vrs",
            "kvb",
            "vvs",
            "ssb",
            "uestra",
            "dvb",
            "rheinbahn",
            "deutschlandticket",
            "deutschland ticket",
            "d ticket",
            "*nahverkehr*",
            "*verkehrsbetrieb*",
            "*verkehrsverbund*",
            "*verkehrsgesellschaft*",
            "eurobahn",
            "westfalenbahn",
            "nationalexpress",
            "national express",
            "metronom",
            "go ahead",
            "odeg",
            "abellio",
            "*fahrkarte*",
            "*fahrschein*",
        ],
    ),
    e(
        "mobilitaet.werkstatt",
        "Werkstatt",
        Ausgabe,
        &[
            "atu",
            "a t u",
            "pitstop",
            "vergoelst",
            "euromaster",
            "*werkstatt*",
            "*autohaus*",
            "*kfz service*",
            "tuev",
            "dekra",
            "gtue",
            "*reifen*",
        ],
    ),
    e(
        "mobilitaet",
        "Parken, Taxi oder Autopflege",
        Ausgabe,
        &[
            "*parkhaus*",
            "parken",
            "parkgebuehr*",
            "parkticket",
            "apcoa",
            "contipark",
            "easypark",
            "parkster",
            "q park",
            "*parkautomat*",
            "taxi",
            "*taxi*",
            "uber",
            "free now",
            "bolt",
            "*waschstrasse*",
            "*waschanlage*",
            "car wash",
            "mr wash",
            "share now",
            "miles mobility",
            "sixt",
            "europcar",
            "maut",
        ],
    ),
    // ── Versicherungen ──
    e(
        "versicherungen.kranken",
        "Krankenkasse",
        Ausgabe,
        &[
            "*krankenkasse*",
            "*krankenversicherung*",
            "aok",
            "techniker",
            "tk",
            "barmer",
            "dak",
            "dak gesundheit",
            "ikk",
            "bkk",
            "knappschaft",
            "hkk",
        ],
    ),
    e(
        "versicherungen.kfz",
        "Kfz-Versicherung",
        Ausgabe,
        &["*kfz versicherung*", "kfz haftpflicht", "autoversicherung"],
    ),
    e(
        "versicherungen.haftpflicht_hausrat",
        "Haftpflicht oder Hausrat",
        Ausgabe,
        &["*haftpflicht*", "*hausrat*", "*wohngebaeude*"],
    ),
    e(
        "versicherungen.leben",
        "Leben oder Berufsunfähigkeit",
        Ausgabe,
        &[
            "*lebensversicherung*",
            "*berufsunfaehigkeit*",
            "*risikoleben*",
            "cosmos direkt",
            "cosmosdirekt",
        ],
    ),
    e(
        "versicherungen",
        "Versicherung",
        Ausgabe,
        &[
            "*versicherung*",
            "allianz",
            "huk coburg",
            "huk",
            "huk24",
            "axa",
            "ergo",
            "generali",
            "devk",
            "lvm",
            "provinzial",
            "signal iduna",
            "debeka",
            "r v",
            "wuerttembergische",
            "zurich",
            "gothaer",
            "barmenia",
            "hdi",
            "hanse merkur",
            "hansemerkur",
            "continentale",
            "nuernberger",
            "alte leipziger",
            "arag",
            "roland rechtsschutz",
            "verti",
            "da direkt",
            "check24 versicherung*",
            "wgv",
            "vhv",
            "itzehoer",
            "ruv",
            "sv sparkassenversicherung",
        ],
    ),
    // ── Abos ──
    e(
        "abos.streaming",
        "Streaming oder Musik",
        Ausgabe,
        &[
            "netflix",
            "spotify",
            "disney",
            "disney plus",
            "amazon prime",
            "prime video",
            "dazn",
            "sky deutschland",
            "sky",
            "wow",
            "rtl",
            "joyn",
            "paramount",
            "apple com bill",
            "apple services",
            "itunes",
            "youtube premium",
            "youtube",
            "audible",
            "deezer",
            "tidal",
            "apple music",
            "crunchyroll",
            "magentatv",
            "waipu",
            "zattoo",
        ],
    ),
    e(
        "abos.telefon",
        "Telefon und Internet",
        Ausgabe,
        &[
            "telekom",
            "telekom deutschland",
            "vodafone",
            "o2",
            "telefonica",
            "1 1 telecom",
            "1 1 versatel",
            "1 1 internet",
            "1und1",
            "congstar",
            "drillisch",
            "freenet",
            "mobilcom",
            "klarmobil",
            "aldi talk",
            "lidl connect",
            "fraenk",
            "simyo",
            "blau de",
            "winsim",
            "pyur",
            "netcologne",
            "m net",
            "ewe tel",
            "deutsche glasfaser",
            "htp",
            "osnatel",
            "*mobilfunk*",
            "*telefonrechnung*",
            "*internetanschluss*",
        ],
    ),
    e(
        "abos.zeitung",
        "Zeitung",
        Ausgabe,
        &[
            "*zeitung*",
            "spiegel",
            "zeit verlag",
            "faz",
            "sueddeutsche",
            "handelsblatt",
            "*verlag*",
            "readly",
        ],
    ),
    e(
        "abos.mitgliedschaften",
        "Mitgliedschaft",
        Ausgabe,
        &[
            "adac",
            "*mitgliedsbeitrag*",
            "*mitgliedschaft*",
            "gewerkschaft",
            "ver di",
            "ig metall",
        ],
    ),
    e(
        "abos",
        "Software oder Dienst im Abo",
        Ausgabe,
        &[
            "microsoft",
            "adobe",
            "dropbox",
            "icloud",
            "google one",
            "google storage",
            "openai",
            "chatgpt",
            "patreon",
            "nintendo",
            "playstation",
            "xbox",
            "steam",
            "1password",
            "*abonnement*",
        ],
    ),
    // ── Gesundheit ──
    e(
        "gesundheit.apotheke",
        "Apotheke",
        Ausgabe,
        &[
            "*apotheke*",
            "docmorris",
            "shop apotheke",
            "medpex",
            "mycare",
            "sanicare",
            "aponeo",
        ],
    ),
    e(
        "gesundheit.arzt",
        "Arzt oder Praxis",
        Ausgabe,
        &[
            "*zahnarzt*",
            "*arztpraxis*",
            "*aerztehaus*",
            "*hausarzt*",
            "*physiotherap*",
            "*krankengymnastik*",
            "*kieferorthop*",
            "*zahnaerzt*",
            "praxis dr",
            "dr med",
            "*labor*",
            "fielmann",
            "apollo optik",
            "*optik*",
            "*hoerakustik*",
            "*klinikum*",
            "*krankenhaus*",
        ],
    ),
    // ── Freizeit ──
    e(
        "freizeit.restaurant",
        "Restaurant oder Lieferdienst",
        Ausgabe,
        &[
            "lieferando",
            "wolt",
            "uber eats",
            "mcdonalds",
            "mc donalds",
            "burger king",
            "kfc",
            "subway",
            "starbucks",
            "vapiano",
            "nordsee",
            "*pizza*",
            "*doener*",
            "*imbiss*",
            "*restaurant*",
            "*gaststaette*",
            "*ristorante*",
            "*pizzeria*",
            "*trattoria*",
            "*gasthaus*",
            "*gasthof*",
            "cafe",
            "*cafe*",
            "*bistro*",
            "*brauhaus*",
            "*steakhouse*",
            "*sushi*",
            "dean david",
            "l osteria",
            "block house",
            "hans im glueck",
            "five guys",
            "dominos",
            "joeys",
            "call a pizza",
            "coffee fellows",
            "espresso house",
            "balzac",
            "*kantine*",
            "*mensa*",
            "*eiscafe*",
        ],
    ),
    e(
        "freizeit.ausfluege",
        "Ausflug oder Kino",
        Ausgabe,
        &[
            "cinemaxx",
            "cineplex",
            "cinestar",
            "uci",
            "*kino*",
            "eventim",
            "ticketmaster",
            "*freizeitpark*",
            "*zoo*",
            "*tierpark*",
            "*schwimmbad*",
            "*hallenbad*",
            "*freibad*",
            "*therme*",
            "*museum*",
            "*theater*",
            "*kletter*",
        ],
    ),
    e(
        "freizeit.sport_verein",
        "Sport oder Verein",
        Ausgabe,
        &[
            "mcfit",
            "fitx",
            "clever fit",
            "fitness first",
            "*fitness*",
            "urban sports",
            "john reed",
            "kieser",
            "*sportverein*",
            "tsv",
            "vfl",
            "vfb",
            "decathlon",
            "intersport",
            "sportscheck",
            "*sportverein*",
            "*turnverein*",
        ],
    ),
    e(
        "freizeit.buecher_medien",
        "Bücher und Medien",
        Ausgabe,
        &[
            "thalia",
            "hugendubel",
            "mayersche",
            "*buchhandlung*",
            "weltbild",
            "kindle",
            "tolino",
            "google play",
            "*buecher*",
        ],
    ),
    e(
        "freizeit.urlaub",
        "Reise",
        Ausgabe,
        &[
            "booking com",
            "airbnb",
            "expedia",
            "lufthansa",
            "eurowings",
            "ryanair",
            "easyjet",
            "condor",
            "tuifly",
            "tui",
            "*hotel*",
            "*ferienwohnung*",
            "*reisebuero*",
            "check24 reisen",
            "holidaycheck",
        ],
    ),
    // ── Persönliches ──
    e(
        "persoenliches.friseur",
        "Friseur",
        Ausgabe,
        &[
            "*friseur*",
            "*frisoer*",
            "*haarstudio*",
            "*hair*",
            "*barber*",
            "klier",
            "*kosmetik*",
            "*nagelstudio*",
        ],
    ),
    e(
        "persoenliches.kleidung",
        "Kleidung oder Schuhe",
        Ausgabe,
        &[
            "h m",
            "hm",
            "c a mode*",
            "zara de",
            "zara deutschland",
            "primark",
            "kik",
            "takko",
            "ernstings",
            "tk maxx",
            "peek cloppenburg",
            "breuninger",
            "zalando",
            "about you",
            "deichmann",
            "snipes",
            "new yorker",
            "bonprix",
            "tom tailor",
            "s oliver",
            "esprit",
            "jack wolfskin",
            "uniqlo",
            "hollister",
            "*schuhe*",
            "*schuhhaus*",
            "*modehaus*",
            "mode",
        ],
    ),
    // ── Kinder ──
    e(
        "kinder.kita_schule",
        "Kita oder Schule",
        Ausgabe,
        &[
            "kita",
            "*kita*",
            "*kindergarten*",
            "*kindertages*",
            "*kitagebuehr*",
            "*kitabeitrag*",
            "*schulgeld*",
            "*elternbeitrag*",
            "ogs",
            "*schulverein*",
            "*foerderverein*",
            "*nachhilfe*",
        ],
    ),
    e(
        "kinder.spielzeug",
        "Spielzeug",
        Ausgabe,
        &[
            "smyths",
            "mytoys",
            "toys r us",
            "lego",
            "*spielwaren*",
            "*spielzeug*",
            "playmobil",
        ],
    ),
    // ── Sonstiges ──
    e(
        "sonstiges.gebuehren",
        "Gebühr",
        Ausgabe,
        &[
            "beitragsservice",
            "rundfunk",
            "rundfunkbeitrag",
            "ard zdf",
            "*kontofuehrung*",
            "*entgelt*",
            "*gebuehr*",
            "*kartenpreis*",
            "*jahrespreis*",
            "*rechnungsabschluss*",
            "*bearbeitungsgebuehr*",
        ],
    ),
    e(
        "sonstiges.spenden",
        "Spende",
        Ausgabe,
        &[
            "*spende*",
            "unicef",
            "drk",
            "rotes kreuz",
            "aerzte ohne grenzen",
            "caritas",
            "diakonie",
            "misereor",
            "brot fuer die welt",
            "greenpeace",
            "wwf",
            "sos kinderdorf",
            "betterplace",
            "malteser",
            "johanniter",
            "*tafel*",
        ],
    ),
    // ── Einnahmen ──
    e(
        "gehalt",
        "Lohn oder Gehalt",
        Einnahme,
        &[
            "lohn",
            "gehalt",
            "*bezuege*",
            "lohnabrechnung",
            "*entgeltabrechnung*",
            "*gehaltszahlung*",
        ],
    ),
    e(
        "kindergeld",
        "Kindergeld",
        Einnahme,
        &["kindergeld", "familienkasse"],
    ),
    e(
        "erstattung.krankenkasse",
        "Erstattung der Krankenkasse",
        Einnahme,
        &[
            "*krankenkasse*",
            "*krankenversicherung*",
            "aok",
            "techniker",
            "tk",
            "barmer",
            "dak",
            "ikk",
            "bkk",
            "knappschaft",
            "hkk",
            "debeka",
        ],
    ),
    e(
        "erstattung.steuer",
        "Steuererstattung",
        Einnahme,
        &["finanzamt", "*steuererstattung*", "*einkommensteuer*"],
    ),
    e(
        "erstattung.versicherung",
        "Erstattung einer Versicherung",
        Einnahme,
        &[
            "*versicherung*",
            "allianz",
            "huk coburg",
            "axa",
            "ergo",
            "generali",
            "devk",
        ],
    ),
    e(
        "sonstige_einnahme.zinsen",
        "Zinsen",
        Einnahme,
        &["zinsen", "*habenzins*", "*zinsgutschrift*", "zinsertrag"],
    ),
];

/// Was das Händlerwissen erkannt hat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Treffer {
    /// Kennung der Standard-Kategorie, z. B. „mobilitaet.tanken“.
    pub kennung: &'static str,
    /// Art in Worten, z. B. „Tankstelle“.
    pub art: &'static str,
}

/// Text in Vergleichsform: klein, Umlaute als ae/oe/ue/ss, nur Buchstaben und Ziffern, Ziffern
/// von Buchstaben getrennt („REWE1234“ → „rewe 1234“), einfache Leerzeichen.
pub fn falten(text: &str) -> Vec<String> {
    let mut aus = String::with_capacity(text.len() + 8);
    // Art des letzten Zeichens: Some(true) = Ziffer, Some(false) = Buchstabe, None = Trenner.
    let mut letzte: Option<bool> = None;
    for c in text.chars().flat_map(char::to_lowercase) {
        let (teil, ziffer): (&str, bool) = match c {
            'ä' => ("ae", false),
            'ö' => ("oe", false),
            'ü' => ("ue", false),
            'ß' => ("ss", false),
            'é' | 'è' | 'ê' => ("e", false),
            'á' | 'à' | 'â' => ("a", false),
            'ó' | 'ò' => ("o", false),
            // „McDonald's“: Apostroph trennt nicht.
            '\'' | '’' | '´' | '`' => continue,
            c if c.is_alphanumeric() => {
                let ziffer = c.is_ascii_digit();
                if letzte.is_some_and(|v| v != ziffer) {
                    aus.push(' ');
                }
                aus.push(c);
                letzte = Some(ziffer);
                continue;
            }
            _ => {
                aus.push(' ');
                letzte = None;
                continue;
            }
        };
        if letzte.is_some_and(|v| v != ziffer) {
            aus.push(' ');
        }
        aus.push_str(teil);
        letzte = Some(ziffer);
    }
    aus.split_whitespace().map(str::to_string).collect()
}

fn wort_passt(muster: &str, wort: &str) -> bool {
    match (muster.strip_prefix('*'), muster.strip_suffix('*')) {
        (Some(_), Some(_)) => {
            let kern = &muster[1..muster.len() - 1];
            wort.contains(kern)
        }
        (None, Some(anfang)) => wort.starts_with(anfang),
        (Some(ende), None) => wort.ends_with(ende),
        (None, None) => wort == muster,
    }
}

/// Länge des passenden Musters (Zeichen ohne `*`), wenn es im Text vorkommt.
fn passt(muster: &str, woerter: &[String]) -> Option<usize> {
    let teile: Vec<&str> = muster.split(' ').collect();
    if teile.is_empty() || woerter.len() < teile.len() {
        return None;
    }
    let treffer = (0..=woerter.len() - teile.len()).any(|start| {
        teile
            .iter()
            .enumerate()
            .all(|(i, m)| wort_passt(m, &woerter[start + i]))
    });
    treffer.then(|| {
        // Genauer = mehr Wörter, dann mehr Buchstaben; Wortteile („*tankstell*“) zählen etwas weniger.
        teile.len() * 100 + muster.chars().filter(|c| *c != '*').count() * 2
            - usize::from(muster.contains('*'))
    })
}

/// Muster, die auch etwas ganz anderes heißen (Vornamen, gewöhnliche Wörter, Orte). Sie gelten
/// nur als letzter Ausweg (Review 3, Befund 7):
/// - erst, wenn kein anderes Muster passt (weder in der Gegenpartei noch im Zweck);
/// - in der Gegenpartei nur als erstes Wort und mit einem Zeichen für einen Laden (Filialnummer,
///   „Markt“, „Filiale“, „Discount“, „sagt danke“ …), als ganze Gegenpartei („NETTO“) oder bei
///   Kartenzahlung;
/// - im Verwendungszweck nur bei Kartenzahlung oder einem Zahlungsdienst (PayPal, Klarna …);
/// - nie, wenn Bank, Sparkasse, Darlehen, Kredit, Leasing, Finanzierung oder Energie im Text stehen.
///
/// Kurze Kürzel (ein Wort mit höchstens drei Zeichen: „dm“, „jet“, „tk“, „aok“) gelten in der
/// Gegenpartei wie bisher, im Zweck aber nur bei Kartenzahlung – und nie neben einem Ausschlusswort.
const MEHRDEUTIG: &[&str] = &[
    "netto",
    "real",
    "hit",
    "combi",
    "konsum",
    "markant",
    "globus",
    "penny",
    "norma",
    "famila",
    "getraenke",
    "avia",
    "action",
    "expert",
    "roller",
    "wish",
    "mode",
    "kodi",
    "steam",
    "ergo",
    "bolt",
    "parken",
];

fn mehrdeutig(muster: &str) -> bool {
    MEHRDEUTIG.contains(&muster)
}

fn kurz(muster: &str) -> bool {
    !mehrdeutig(muster)
        && !muster.contains('*')
        && !muster.contains(' ')
        && muster.chars().count() <= 3
}

/// Wörter, bei denen ein mehrdeutiges Muster nie gilt: Banken, Kredite, Leasing, Energie.
fn ausschluss(wort: &str) -> bool {
    wort.contains("bank")
        || wort.starts_with("sparkasse")
        || wort.contains("darlehen")
        || (wort.contains("kredit") && !wort.contains("kreditkart"))
        || wort.contains("leasing")
        || wort.contains("finanz")
        || wort == "financial"
        || wort.contains("energie")
}

/// Kartenzahlung oder Zahlungsdienst: Dann steht der eigentliche Händler oft im Zweck.
fn kartenzahlung(woerter: &[String]) -> bool {
    woerter.iter().any(|w| {
        matches!(
            w.as_str(),
            "girocard"
                | "visa"
                | "mastercard"
                | "maestro"
                | "kartenzahlung"
                | "kontaktlos"
                | "ec"
                | "pos"
                | "paypal"
                | "klarna"
                | "sumup"
                | "zettle"
        ) || w.starts_with("debitk")
            || w.starts_with("kreditkart")
            || w.contains("kartenumsatz")
    })
}

/// Sieht die Gegenpartei nach einem Laden aus (nicht nach einer Person oder Firma mit gleichem Wort)?
fn ladenzeichen(woerter: &[String]) -> bool {
    woerter.len() == 1
        || woerter.iter().skip(1).any(|w| {
            w.chars().all(|c| c.is_ascii_digit())
                || w.contains("markt")
                || matches!(
                    w.as_str(),
                    "filiale"
                        | "fil"
                        | "discount"
                        | "warenhaus"
                        | "sb"
                        | "danke"
                        | "station"
                        | "center"
                        | "marken"
                )
        })
}

fn bester(
    woerter: &[String],
    richtung: Richtung,
    erlaubt: impl Fn(&str) -> bool,
) -> Option<(usize, &'static Eintrag)> {
    let mut beste: Option<(usize, &'static Eintrag)> = None;
    for eintrag in WISSEN.iter().filter(|e| e.richtung == richtung) {
        for m in eintrag.muster.iter().filter(|m| erlaubt(m)) {
            if let Some(guete) = passt(m, woerter)
                && beste.is_none_or(|(b, _)| guete > b)
            {
                beste = Some((guete, eintrag));
            }
        }
    }
    beste
}

/// Erkennt die Art einer Buchung aus Gegenpartei und Verwendungszweck. Ausgaben nur in
/// Ausgaben-Kategorien, Einnahmen nur in Einnahmen-Kategorien; 0 € wird nicht erkannt.
pub fn erkennen(gegenpartei: &str, zweck: &str, betrag: Cent) -> Option<Treffer> {
    let richtung = if betrag.ist_negativ() {
        Ausgabe
    } else if betrag.als_cent() > 0 {
        Einnahme
    } else {
        return None;
    };
    let gp = falten(gegenpartei);
    let zw = falten(zweck);
    let ausgeschlossen = gp.iter().chain(&zw).any(|w| ausschluss(w));
    let karte = kartenzahlung(&gp) || kartenzahlung(&zw);
    let eindeutig = |m: &str| !mehrdeutig(m) && !kurz(m);
    let erstes = gp.first().cloned();
    let als_erstes = |m: &str| erstes.as_deref() == m.split(' ').next();
    let treffer = bester(&gp, richtung, |m| {
        eindeutig(m) || (kurz(m) && !ausgeschlossen)
    })
    .or_else(|| {
        bester(&zw, richtung, |m| {
            eindeutig(m) || (kurz(m) && karte && !ausgeschlossen)
        })
    })
    .or_else(|| {
        if ausgeschlossen {
            return None;
        }
        (ladenzeichen(&gp) || karte)
            .then(|| bester(&gp, richtung, |m| mehrdeutig(m) && als_erstes(m)))
            .flatten()
            .or_else(|| karte.then(|| bester(&zw, richtung, mehrdeutig)).flatten())
    });
    let (_, eintrag) = treffer?;
    Some(Treffer {
        kennung: eintrag.kennung,
        art: eintrag.art,
    })
}

/// Satz für die Buchung: „automatisch erkannt: Tankstelle (eingebautes Händlerwissen)“.
pub fn notiz(gegenpartei: &str, zweck: &str, betrag: Cent) -> String {
    match erkennen(gegenpartei, zweck, betrag) {
        Some(t) => format!("automatisch erkannt: {} (eingebautes Händlerwissen)", t.art),
        None => "automatisch erkannt (eingebautes Händlerwissen)".into(),
    }
}

/// Ist das Händlerwissen eingeschaltet (Einstellung, Standard: ja)?
pub fn ein(h: &Haushalt) -> Ergebnis<bool> {
    Ok(einstellungen::lesen(h, EINSTELLUNG)?.trim() != "nein")
}

/// Kennung → Id der aktiven Kategorien; fehlt eine Unterkategorie (ausgeblendet, gelöscht), gilt
/// ihre Hauptkategorie, sofern sie aktiv ist.
fn kategorien_je_kennung(h: &Haushalt) -> Ergebnis<HashMap<String, i64>> {
    let mut stmt = h
        .conn
        .prepare("SELECT kennung, id FROM kategorie WHERE kennung IS NOT NULL AND aktiv = 1")?;
    let liste = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
        .collect::<Result<HashMap<_, _>, _>>()?;
    Ok(liste)
}

fn kategorie_id(je_kennung: &HashMap<String, i64>, kennung: &str) -> Option<i64> {
    je_kennung.get(kennung).copied().or_else(|| {
        kennung
            .split_once('.')
            .and_then(|(haupt, _)| je_kennung.get(haupt).copied())
    })
}

/// Kommt diese Buchung für das Händlerwissen in Frage? (Ohne jede Zuordnung, nicht aufgeteilt,
/// keine Umbuchung.)
fn offen(u: &Umsatz) -> bool {
    u.kategorie_id.is_none() && u.herkunft.is_none() && !u.aufgeteilt && u.gegenbuchung_id.is_none()
}

/// Die Kategorie, die das Händlerwissen für diese Buchung setzen würde (ohne zu schreiben).
pub(crate) fn vorschlag(je_kennung: &HashMap<String, i64>, u: &Umsatz) -> Option<(i64, Treffer)> {
    let t = erkennen(&u.gegenpartei, &u.zweck, u.betrag)?;
    kategorie_id(je_kennung, t.kennung).map(|id| (id, t))
}

/// Welche dieser Buchungen das Händlerwissen zuordnen würde (Ids; für Schätzungen, ohne zu schreiben).
pub(crate) fn erkennbare(h: &Haushalt, umsaetze: &[Umsatz]) -> Ergebnis<Vec<i64>> {
    if !ein(h)? {
        return Ok(Vec::new());
    }
    let je_kennung = kategorien_je_kennung(h)?;
    Ok(umsaetze
        .iter()
        .filter(|u| offen(u) && vorschlag(&je_kennung, u).is_some())
        .map(|u| u.id)
        .collect())
}

/// Ordnet Buchungen ohne Kategorie nach dem Händlerwissen zu. Rückgabe: Anzahl zugeordneter.
/// Ist die Einstellung aus, geschieht nichts.
pub fn anwenden(h: &Haushalt, ids: &[i64]) -> Ergebnis<usize> {
    h.schreibbar()?;
    if ids.is_empty() || !ein(h)? {
        return Ok(0);
    }
    let je_kennung = kategorien_je_kennung(h)?;
    // Was ein Mensch zurückgenommen hat (KI und Automatik › Protokoll), geschieht nicht noch einmal von selbst.
    let zurueck: std::collections::HashSet<i64> = {
        let mut stmt = h.conn.prepare(
            "SELECT bezug_id FROM ki_zurueck WHERE aktion = 'kategorie' AND bezug_art = 'umsatz'",
        )?;
        stmt.query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?
    };
    let mut anzahl = 0;
    for u in umsaetze_mit_ids(h, ids)? {
        if !offen(&u) || zurueck.contains(&u.id) {
            continue;
        }
        if let Some((id, _)) = vorschlag(&je_kennung, &u) {
            kategorie_schreiben(h, u.id, Some(id), Some(Herkunft::Haendler), None)?;
            anzahl += 1;
        }
    }
    Ok(anzahl)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn art(gegenpartei: &str, zweck: &str, cent: i64) -> Option<&'static str> {
        erkennen(gegenpartei, zweck, Cent::new(cent)).map(|t| t.kennung)
    }

    #[test]
    fn falten_trennt_punkte_ziffern_und_umlaute() {
        assert_eq!(
            falten("WESTFALEN.TANKSTELLE/MUSTERSTADT"),
            ["westfalen", "tankstelle", "musterstadt"]
        );
        assert_eq!(
            falten("REWE1234 SAGT DANKE"),
            ["rewe", "1234", "sagt", "danke"]
        );
        assert_eq!(falten("Bäckerei Krüger"), ["baeckerei", "krueger"]);
        assert_eq!(falten("H&M 0815"), ["h", "m", "0815"]);
        assert_eq!(falten("McDonald's"), ["mcdonalds"]);
        assert_eq!(falten("  --  "), Vec::<String>::new());
    }

    #[test]
    fn kartenzahlungen_wie_im_export_werden_erkannt() {
        // Gegenpartei leer, alles im Verwendungszweck (so liefern manche Exporte Kartenzahlungen).
        assert_eq!(
            art(
                "",
                "WESTFALEN.TANKSTELLE/MUSTERSTADT · VISA Debitkartenumsatz vom 12.11.2026",
                -6512
            ),
            Some("mobilitaet.tanken")
        );
        assert_eq!(
            art(
                "WESTFALEN.TANKSTELLE/MUSTERSTADT",
                "VISA Debitkartenumsatz vom 12.11.2026",
                -6512
            ),
            Some("mobilitaet.tanken")
        );
        assert_eq!(
            art("ARAL STATION 4711", "Kartenzahlung girocard", -4999),
            Some("mobilitaet.tanken")
        );
        assert_eq!(
            art("SHELL 1234 BEISPIELSTADT", "", -7020),
            Some("mobilitaet.tanken")
        );
        assert_eq!(
            art(
                "REWE1234//BEISPIELSTADT/DE",
                "2026-11-14T18:12 Debitk.0 2027-12",
                -2345
            ),
            Some("lebensmittel.supermarkt")
        );
        assert_eq!(
            art("EDEKA CENTER MUSTERMANN", "Kartenzahlung", -1899),
            Some("lebensmittel.supermarkt")
        );
        assert_eq!(
            art("DM-DROGERIE MARKT SAGT DANKE", "", -1234),
            Some("haushalt.drogerie")
        );
        assert_eq!(
            art("Stadt-Apotheke am Markt", "Kartenzahlung", -1590),
            Some("gesundheit.apotheke")
        );
        assert_eq!(
            art("BAECKEREI SONNENSCHEIN", "VISA Debitkartenumsatz", -420),
            Some("lebensmittel.baecker_markt")
        );
        assert_eq!(
            art("IONITY GMBH", "Ladevorgang", -2860),
            Some("mobilitaet.tanken")
        );
    }

    #[test]
    fn das_genauere_muster_gewinnt() {
        assert_eq!(art("ALDI TALK", "Aufladung", -1500), Some("abos.telefon"));
        assert_eq!(
            art("ALDI SUED", "Kartenzahlung", -3412),
            Some("lebensmittel.supermarkt")
        );
        assert_eq!(
            art("AMAZON PRIME", "Mitgliedschaft", -899),
            Some("abos.streaming")
        );
        assert_eq!(
            art("AMZN Mktp DE", "Bestellung 302-1", -2999),
            Some("haushalt")
        );
        assert_eq!(
            art("ENBW MOBILITY+", "Laden", -1200),
            Some("mobilitaet.tanken")
        );
        assert_eq!(
            art("EnBW Energie", "Abschlag Strom", -8500),
            Some("energie.strom")
        );
    }

    #[test]
    fn haendler_im_zweck_bei_zahlungsdiensten() {
        assert_eq!(
            art(
                "PayPal Europe S.a.r.l. et Cie S.C.A",
                "PP.1234.PP . NETFLIX INTERNATIONAL, Ihr Einkauf bei NETFLIX",
                -1399
            ),
            Some("abos.streaming")
        );
        // Ohne Händler im Text: nichts.
        assert_eq!(
            art("PayPal Europe S.a.r.l.", "PP.1234.PP Einkauf", -1399),
            None
        );
    }

    #[test]
    fn richtung_zaehlt() {
        // Einnahme von der Krankenkasse ist eine Erstattung, keine Ausgabe.
        assert_eq!(
            art("Techniker Krankenkasse", "Erstattung Zahnreinigung", 4000),
            Some("erstattung.krankenkasse")
        );
        assert_eq!(
            art("Techniker Krankenkasse", "Beitrag 11/2026", -21000),
            Some("versicherungen.kranken")
        );
        assert_eq!(
            art("Familienkasse", "Kindergeld 11/2026", 25500),
            Some("kindergeld")
        );
        // Erstattung eines Händlers: keine Einnahmen-Kategorie bekannt → offen.
        assert_eq!(art("REWE Markt", "Rueckerstattung", 299), None);
        assert_eq!(art("REWE Markt", "", 0), None);
    }

    #[test]
    fn personen_und_unklares_bleiben_offen() {
        assert_eq!(art("Max Beispielmann", "Danke fuers Auslegen", -2000), None);
        assert_eq!(art("Unbekannt GmbH", "Rechnung 17", -1500), None);
        assert_eq!(art("", "", -1500), None);
        // Ein Name, der ein Wort enthält, aber kein ganzes Wort ist.
        assert_eq!(
            art("Shellenberg Beispiel", "Miete Garage", -5000),
            Some("wohnen.miete")
        );
        assert_eq!(art("Jetzinger Beispiel", "Geschenk", -2000), None);
    }

    /// Review 3, Befund 7: Mehrdeutige Wörter ordnen nicht mehr falsch zu.
    #[test]
    fn mehrdeutige_woerter_ordnen_nicht_falsch_zu() {
        // „Westfalen“ ist hier ein Stromversorger, keine Tankstelle.
        assert_eq!(
            art("Westfalen Weser Energie GmbH", "Abschlag 11/2026", -8500),
            Some("energie")
        );
        // Der Name in der Gegenpartei gilt vor dem Zweck: Hauptkategorie Energie.
        assert_eq!(
            art(
                "Westfalen Weser Energie GmbH",
                "Abschlag Strom 11/2026",
                -8500
            ),
            Some("energie")
        );
        // Bank mit „Westfalen“ im Namen, Darlehen: nichts.
        assert_eq!(
            art(
                "Volksbank in Westfalen eG",
                "Darlehen 4711 Rate 11/2026",
                -35000
            ),
            None
        );
        assert_eq!(art("Sparkasse Westfalen", "Rate", -20000), None);
        // Leasing beim Autohersteller ist kein Tanken.
        assert_eq!(
            art("Tesla Financial Services", "Leasing Vertrag 4711", -49900),
            None
        );
        // „netto“ im Zweck einer Rechnung ist kein Supermarkt.
        assert_eq!(
            art(
                "Muster Handwerk GmbH",
                "Rechnung 1234 netto 30 Tage",
                -50000
            ),
            None
        );
        assert_eq!(art("", "Rechnung 1234 netto 30 Tage", -50000), None);
        // Heizöl-Händler mit „Oil“ im Namen: Heizung, nicht Tanken.
        assert_eq!(
            art("Heizoel Beispiel Oil GmbH", "Lieferung 2000 l", -180000),
            Some("energie.heizung")
        );
        // Vornamen und gewöhnliche Wörter in Personen- und Firmennamen.
        assert_eq!(art("Norma Beispiel", "Geburtstag", -2000), None);
        assert_eq!(art("Penny Muster", "Danke", -1500), None);
        assert_eq!(art("Real Estate Beispiel GmbH", "Stellplatz", -9000), None);
        assert_eq!(
            art(
                "Real Estate Beispiel GmbH",
                "Miete Stellplatz 11/2026",
                -9000
            ),
            Some("wohnen.miete")
        );
        assert_eq!(art("Hit Radio Beispiel", "Gewinnspiel", -500), None);
        assert_eq!(art("Beispiel GmbH", "Hit Liste 2026", -500), None);
        // Kurze Kürzel im Zweck nur bei Kartenzahlung.
        assert_eq!(art("Muster AG", "Rechnung DM 1990", -500), None);
        // „Jet“ als Teil eines Firmennamens bei einer Bank: nichts.
        assert_eq!(art("Jet Bank Beispiel", "Kredit", -500), None);
    }

    /// Die bekannten Läden mit mehrdeutigem Namen werden weiter erkannt.
    #[test]
    fn mehrdeutige_namen_mit_ladenzeichen_werden_erkannt() {
        assert_eq!(
            art("NETTO MARKEN-DISCOUNT", "Kartenzahlung", -2345),
            Some("lebensmittel.supermarkt")
        );
        assert_eq!(
            art("NETTO FIL. 4711", "", -2345),
            Some("lebensmittel.supermarkt")
        );
        assert_eq!(art("Netto", "", -2345), Some("lebensmittel.supermarkt"));
        assert_eq!(
            art(
                "",
                "NETTO 4711 BEISPIELSTADT · VISA Debitkartenumsatz",
                -2345
            ),
            Some("lebensmittel.supermarkt")
        );
        assert_eq!(
            art("PENNY.Markt GmbH", "", -1999),
            Some("lebensmittel.supermarkt")
        );
        assert_eq!(
            art("HIT Markt 12", "", -4521),
            Some("lebensmittel.supermarkt")
        );
        assert_eq!(
            art("JET 1234 BEISPIELSTADT", "", -6000),
            Some("mobilitaet.tanken")
        );
        assert_eq!(
            art("WESTFALEN TANKSTELLE 4711", "", -6000),
            Some("mobilitaet.tanken")
        );
        assert_eq!(
            art("Westfalen AG", "Tankkarte", -6000),
            Some("mobilitaet.tanken")
        );
        assert_eq!(
            art("Tesla Supercharger", "", -2400),
            Some("mobilitaet.tanken")
        );
        assert_eq!(art("DM", "Kartenzahlung", -1234), Some("haushalt.drogerie"));
        assert_eq!(
            art("AOK Nordost", "Beitrag 11/2026", -21000),
            Some("versicherungen.kranken")
        );
    }
}
