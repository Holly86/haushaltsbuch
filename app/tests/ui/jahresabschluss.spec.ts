import { expect, test, type Page } from "@playwright/test";
import { gruppeOeffnen, kennzahlen, oeffneSeite, unterseite } from "./hilfen";

// Schritt 8 · J · Steuer-Jahresabschluss (Steuern › Jahresabschluss). Daten: Beispielhaushalt aus
// dem Kern (vorschau-daten.json); heute ist der 30.11.2026, das Jahr 2026 läuft noch.

async function oeffneAbschluss(page: Page, zusatz = "") {
  await oeffneSeite(page, `steuern&reiter=jahresabschluss${zusatz}`);
  await page.locator("[data-ja-gruppe]").first().waitFor();
}

function gruppe(page: Page, kennung: string) {
  return page.locator(`[data-ja-gruppe="${kennung}"]`);
}

/** Klappt eine Gruppe auf (falls zu). */
async function aufklappen(page: Page, kennung: string) {
  const knopf = gruppe(page, kennung).locator(".abschnitt__knopf");
  if ((await knopf.getAttribute("aria-expanded")) !== "true")
    await knopf.click();
}

function punkt(page: Page, titel: string | RegExp) {
  return page
    .locator("[data-ja-punkt]")
    .filter({ has: page.locator(".ja-punkt__titel", { hasText: titel }) });
}

async function ohneUeberlauf(page: Page, was: string) {
  const masse = await page.evaluate(() => ({
    inhalt: document.documentElement.scrollWidth,
    fenster: document.documentElement.clientWidth,
  }));
  expect(
    masse.inhalt,
    `${was}: kein seitliches Überlaufen`,
  ).toBeLessThanOrEqual(masse.fenster);
}

test.describe("Bildvergleich Jahresabschluss", () => {
  test("jahresabschluss", async ({ page }) => {
    await oeffneAbschluss(page);
    await aufklappen(page, "bescheinigungen");
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.mouse.move(240, 160);
    await expect(page).toHaveScreenshot("jahresabschluss.png", {
      fullPage: true,
    });
  });

  test("jahresabschluss-ki", async ({ page }) => {
    await oeffneAbschluss(page, "&ki=1");
    await page.getByRole("button", { name: "Mit KI vorschlagen" }).click();
    await page
      .locator("[data-ki-bescheinigungen] [data-ki-vorschlag]")
      .first()
      .waitFor();
    await page.mouse.move(240, 160);
    await expect(page).toHaveScreenshot("jahresabschluss-ki.png");
  });

  test("jahresabschluss-dunkel-900px", async ({ page }) => {
    await page.emulateMedia({ colorScheme: "dark" });
    await page.setViewportSize({ width: 900, height: 900 });
    await oeffneAbschluss(page);
    await aufklappen(page, "betriebe");
    await ohneUeberlauf(page, "Jahresabschluss dunkel schmal");
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.mouse.move(70, 160);
    await expect(page).toHaveScreenshot("jahresabschluss-dunkel-900px.png", {
      fullPage: true,
    });
  });
});

test("Jahresabschluss: Unterseite unter Steuern, Jahr in der Kopfleiste, Fortschritt und Frist aus dem Kern", async ({
  page,
}) => {
  await oeffneSeite(page, "steuern&reiter=steuermappe");
  await gruppeOeffnen(page, "steuern");
  await unterseite(page, "Jahresabschluss").click();
  await expect(
    page.getByRole("heading", { level: 1, name: "Jahresabschluss" }),
  ).toBeVisible();
  await expect(unterseite(page, "Jahresabschluss")).toHaveAttribute(
    "aria-current",
    "page",
  );
  const jahr = page.locator("#kopf-kontext").getByLabel("Jahr");
  await expect(jahr.locator("option:checked")).toHaveText("2026");
  await expect(jahr.locator("option")).toHaveText(["2026", "2025"]);

  // Fortschritt als Kennzahl (Anzahl, keine Steuer), Frist mit Wochenende.
  const k = await kennzahlen(page);
  expect(k["jahresabschluss:2026:fortschritt"]).toEqual(["22 %"]);
  await expect(page.locator("[data-fortschritt-unter]")).toHaveText(
    "5 von 22 Punkten erledigt",
  );
  await expect(
    page.getByRole("progressbar", { name: "Erledigt" }),
  ).toHaveAttribute("aria-valuenow", "22");
  await expect(
    page.locator(".kennzahl", { hasText: "Abgabe der Steuererklärung bis" }),
  ).toContainText("Montag, 02.08.2027");
  await expect(page.locator("[data-frist-unter]")).toHaveText("noch 245 Tage");
  await expect(page.locator(".ja-frist-hinweis")).toHaveText(
    "Der 31.07.2027 ist ein Samstag: Es reicht der nächste Werktag.",
  );
  // Ehrlich: Das Jahr läuft noch, es wird keine Steuer berechnet – sichtbar, nicht hinter „?“.
  await expect(page.locator("[data-laufend]")).toContainText(
    "Das Jahr 2026 läuft noch",
  );
  await page.locator("[data-hinweise-weitere]").click();
  await expect(page.locator("[data-keine-steuer]")).toContainText(
    "Hier wird keine Steuer berechnet",
  );

  // Vier Gruppen, die erste mit offenen Punkten ist auf, die anderen zeigen ihre Kurzzeile.
  await expect(page.locator("[data-ja-gruppe]")).toHaveCount(4);
  await expect(
    gruppe(page, "mappen").locator(".abschnitt__knopf"),
  ).toHaveAttribute("aria-expanded", "true");
  await expect(gruppe(page, "mappen").locator("[data-gruppe-kurz]")).toHaveText(
    "1 von 4 erledigt",
  );
  await expect(
    gruppe(page, "bescheinigungen").locator(".abschnitt__knopf"),
  ).toHaveAttribute("aria-expanded", "false");
  await expect(
    gruppe(page, "bescheinigungen").locator("[data-gruppe-kurz]"),
  ).toHaveText("2 von 8 erledigt");
  await expect(
    punkt(page, "Steuermappe Tom").locator("[data-stand-text]"),
  ).toHaveText("1 Angabe fehlt");
  await expect(punkt(page, "Steuermappe Lena")).toContainText(
    "Arbeitskosten fehlen",
  );

  // Genau ein roter Hauptknopf: am Ende „Übergabe an WISO erstellen →“.
  await expect(page.locator("main .knopf--haupt")).toHaveCount(1);
  await expect(page.locator("main .knopf--haupt")).toHaveText(
    "Übergabe an WISO erstellen →",
  );

  // Anderes Jahr über die Kopfleiste: 2025 (Frist vorbei, Abgabe abhakbar).
  await jahr.selectOption("2025");
  await expect(page.locator("[data-laufend]")).toHaveCount(0);
  await aufklappen(page, "abgabe");
  const abgabe = punkt(page, "Steuererklärung 2025 abgegeben");
  await expect(abgabe.locator("[data-stand-text]")).toHaveText(
    "bis 31.07.2026",
  );
  await expect(
    abgabe.getByRole("button", { name: "Als abgegeben vermerken" }),
  ).toBeVisible();
});

test("Jahresabschluss: Sprünge führen zur Stelle, an der man den Punkt erledigt", async ({
  page,
}) => {
  await oeffneAbschluss(page);
  // Steuermappe von Lena, Jahr 2026.
  await punkt(page, "Steuermappe Lena")
    .getByRole("button", { name: "Zur Steuermappe →" })
    .click();
  await expect(
    page.getByRole("heading", { level: 1, name: "Steuermappe" }),
  ).toBeVisible();
  await expect(
    page
      .locator("#kopf-kontext")
      .getByLabel("Person")
      .locator("option:checked"),
  ).toHaveText("Lena");
  await expect(
    page.locator("#kopf-kontext").getByLabel("Jahr").locator("option:checked"),
  ).toHaveText("2026");

  // Betrieb: Fotografie mit Jahr.
  await oeffneAbschluss(page);
  await aufklappen(page, "betriebe");
  await punkt(page, "Fotografie · Belege")
    .getByRole("button", { name: "Zum Journal →" })
    .click();
  await expect(
    page.getByRole("heading", { level: 1, name: "Betriebe" }),
  ).toBeVisible();
  await expect(page.locator("#kopf-kontext")).toContainText("Fotografie");

  // Am Ende: Übergabe an WISO desselben Jahres.
  await oeffneAbschluss(page);
  await page
    .getByRole("button", { name: "Übergabe an WISO erstellen →" })
    .click();
  await expect(
    page.getByRole("heading", { level: 1, name: "Übergabe an WISO" }),
  ).toBeVisible();
  await expect(
    page.locator("#kopf-kontext").getByLabel("Jahr").locator("option:checked"),
  ).toHaveText("2026");

  // Adresse mit Jahr (Sprung aus „Zu erledigen“).
  await oeffneAbschluss(page, "&id=2025");
  await expect(
    page.locator("#kopf-kontext").getByLabel("Jahr").locator("option:checked"),
  ).toHaveText("2025");
});

test("Jahresabschluss: Rücklage mit Rechenweg, dieselbe Zahl wie auf der Seite Betriebe", async ({
  page,
}) => {
  await oeffneAbschluss(page);
  await aufklappen(page, "betriebe");
  const zeile = punkt(page, "Fotografie · Steuerrücklage");
  const zahl = zeile.locator("[data-kennzahl]");
  const name = await zahl.getAttribute("data-kennzahl");
  const text = await zahl.innerText();
  await zeile
    .getByRole("button", {
      name: /Fehlt in der Rücklage: .* – Wie gerechnet\?/,
    })
    .click();
  const dialog = page.locator("[data-seitenpanel]");
  await expect(dialog.getByText("Steuern noch zu zahlen")).toBeVisible();
  await expect(dialog.locator(`[data-kennzahl="${name}"]`)).toHaveText([text, text]);
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);

  // Der Sprung landet beim Abschnitt „Rücklage“ – offen und im Bild – und die Zahl ist dort.
  await zeile.getByRole("button", { name: "Zur Steuerrücklage →" }).click();
  await expect(page).toHaveURL(/reiter=betriebe.*abschnitt=ruecklage/);
  const ziel = page.locator('[data-abschnitt-kennung="ruecklage"]');
  await expect(ziel.locator(".abschnitt__knopf").first()).toHaveAttribute("aria-expanded", "true");
  await expect(ziel).toBeInViewport();
  await expect(ziel.locator(`[data-kennzahl="${name}"]`).first()).toHaveText(text);
  const dort = await kennzahlen(page);
  expect(dort[name!], `Kennzahl ${name} auf der Seite Betriebe`).toBeDefined();
  expect(dort[name!]).toContain(text);
});

test("Jahresabschluss: Sprünge „Zum Journal“ und „Zu den Anlagen“ öffnen den Abschnitt", async ({ page }) => {
  for (const [titel, knopf, kennung] of [
    ["Fotografie · Belege", "Zum Journal →", "journal"],
    ["Fotografie · Anlagen und Abschreibung", "Zu den Anlagen →", "anlagen"],
  ] as const) {
    await oeffneAbschluss(page);
    await aufklappen(page, "betriebe");
    await punkt(page, titel).getByRole("button", { name: knopf }).click();
    const ziel = page.locator(`[data-abschnitt-kennung="${kennung}"]`);
    await expect(ziel.locator(".abschnitt__knopf").first()).toHaveAttribute("aria-expanded", "true");
    await expect(ziel).toBeInViewport();
  }
});

test("Jahresabschluss: Bescheinigungen erfassen, abhaken, ergänzen – jeder Dialog schließt und meldet", async ({
  page,
}) => {
  await oeffneAbschluss(page);
  await aufklappen(page, "bescheinigungen");
  const bes = gruppe(page, "bescheinigungen");
  // Erwartet aus Verträgen, Plan und Konten; eingetroffen aus der Steuermappe; die KI-Markierung.
  await expect(
    punkt(
      page,
      "Beitragsbescheinigung 2026 · Kfz-Versicherung Beispiel",
    ).locator("[data-stand-text]"),
  ).toHaveText("erwartet Anfang 2027");
  await expect(
    punkt(page, "Zinsbescheinigung 2026 · Autobank Muster").locator(
      "[data-stand-text]",
    ),
  ).toHaveText("nicht nötig");
  await expect(
    punkt(page, /Vorsorge Beispiel Versicherung/).locator("[data-stand-text]"),
  ).toHaveText("eingetroffen");
  await expect(
    punkt(page, /Kita Sonnenschein/).locator("[data-von-der-ki]"),
  ).toBeVisible();
  // Ohne KI kein KI-Knopf; selbst ergänzen geht immer.
  await expect(
    bes.getByRole("button", { name: "Mit KI vorschlagen" }),
  ).toHaveCount(0);

  // Als Fall erfassen: Formular der Steuermappe, vorausgefüllt.
  await punkt(page, "Beitragsbescheinigung 2026 · Kfz-Versicherung Beispiel")
    .getByRole("button", { name: "Erfassen …" })
    .click();
  const fall = page.getByRole("dialog", { name: "Bescheinigung erfassen" });
  await expect(fall.getByLabel("Aussteller")).toHaveValue(
    "Kfz-Versicherung Beispiel",
  );
  await page.keyboard.press("Escape");
  await expect(fall).toHaveCount(0);
  await punkt(page, "Beitragsbescheinigung 2026 · Kfz-Versicherung Beispiel")
    .getByRole("button", { name: "Erfassen …" })
    .click();
  await fall.getByLabel("Datum").fill("20.01.2027");
  await fall.getByRole("button", { name: "Speichern" }).click();
  await expect(fall).toHaveCount(0);
  await expect(
    page.getByText("Bescheinigung in der Steuermappe erfasst."),
  ).toBeVisible();

  // Abhaken.
  await punkt(page, "Lohnsteuerbescheinigung 2026 · Muster GmbH")
    .getByRole("button", { name: "Liegt vor" })
    .click();
  await expect(
    page.getByText("„Lohnsteuerbescheinigung 2026 · Muster GmbH“: Liegt vor."),
  ).toBeVisible();

  // Selbst ergänzen: ohne Text ein Fehler im Dialog, mit Text schließt er.
  await bes.getByRole("button", { name: "+ Bescheinigung ergänzen" }).click();
  const neu = page.getByRole("dialog", { name: "Bescheinigung ergänzen" });
  await neu.getByRole("button", { name: "Aufnehmen" }).click();
  await expect(neu.getByRole("alert")).toContainText(
    "Bitte angeben, welche Bescheinigung",
  );
  await neu
    .getByLabel("Welche Bescheinigung?")
    .fill("Bescheinigung der Pflegekasse");
  await neu.getByLabel("Für wen?").selectOption({ label: "Lena" });
  await neu.getByRole("button", { name: "Aufnehmen" }).click();
  await expect(neu).toHaveCount(0);
  await expect(
    page.getByText("„Bescheinigung der Pflegekasse“ steht jetzt in der Liste."),
  ).toBeVisible();
});

test("Jahresabschluss: Die KI schlägt fehlende Bescheinigungen vor, aufgenommen wird nur auf Klick", async ({
  page,
}) => {
  await oeffneAbschluss(page, "&ki=1");
  const knopf = page.getByRole("button", { name: "Mit KI vorschlagen" });
  await expect(knopf).toBeVisible();
  await knopf.click();
  const dialog = page.locator("[data-ki-bescheinigungen]");
  await expect(dialog.getByRole("status")).toHaveText(
    "Die KI schlägt 2 Bescheinigungen vor. Aufgenommen wird nur, was Sie auswählen.",
  );
  const vorschlaege = dialog.locator("[data-ki-vorschlag]");
  await expect(vorschlaege).toHaveCount(2);
  await expect(vorschlaege.first()).toContainText(
    "Bescheinigung über vermögenswirksame Leistungen · Muster GmbH",
  );
  await expect(vorschlaege.first()).toContainText("für Tom");
  await expect(dialog.locator(".knopf--haupt")).toHaveCount(0);
  await vorschlaege
    .first()
    .getByRole("button", { name: "In die Liste" })
    .click();
  await expect(
    vorschlaege.first().getByRole("button", { name: "Aufgenommen" }),
  ).toBeDisabled();
  await expect(
    page.getByText(
      "„Bescheinigung über vermögenswirksame Leistungen“ steht jetzt in der Liste.",
    ),
  ).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
});

test("Jahresabschluss: nur ansehen – keine Knöpfe, die etwas ändern; Sprünge bleiben", async ({
  page,
}) => {
  await oeffneAbschluss(page, "&nurlesen=1");
  await aufklappen(page, "bescheinigungen");
  await expect(page.getByRole("button", { name: "Nicht nötig" })).toHaveCount(
    0,
  );
  await expect(page.getByRole("button", { name: "Erfassen …" })).toHaveCount(0);
  await expect(
    page.getByRole("button", { name: "+ Bescheinigung ergänzen" }),
  ).toHaveCount(0);
  await expect(
    page.getByRole("button", { name: "Vertrag ansehen →" }).first(),
  ).toBeVisible();
});

test("Jahresabschluss: mit der Tastatur bedienbar", async ({ page }) => {
  await oeffneAbschluss(page);
  const knopf = gruppe(page, "abgabe").locator(".abschnitt__knopf");
  await knopf.focus();
  await page.keyboard.press("Enter");
  await expect(knopf).toHaveAttribute("aria-expanded", "true");
  await expect(
    punkt(page, "Übergabe an WISO 2026").locator("[data-stand-text]"),
  ).toHaveText("noch nicht erstellt");
});
