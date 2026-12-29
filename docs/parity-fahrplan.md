# Fahrplan für Feature-Parity und Produktivwechsel

Ausgangsvergleich vom 11.12.2026 · TypeScript `e7347004` · Laravel Rust `0d490f89`

**Die Freigabe ist offen.** Die [lokale Generalprobe](#paket-5--generalprobe-mit-einer-datenkopie) mit synthetischen V50-Daten und der [Datenbankimport aus dem Produktivdump](#nachtrag-zur-datenkopie) auf V49 gelangen jeweils zweimal. Joe hat die drei Betriebswarnungen geklärt und die [drei fehlenden Beispielbilder archivierter Prompts](#dateiabgleich-mit-der-v49-kopie) akzeptiert. Für Paket 6 steht die Probe in der Betriebsumgebung mit gemeinsamem Sicherungsstand, Zeitmessung und Rückschaltung aus.

Dieser Plan ergänzt [Portierung](porting-todo.md) und [Nachaudit](parity-todo.md). Grundlage ist ein Codevergleich. Die offenen Prüfpunkte sind noch keine im Browser oder mit Produktivdaten bestätigten Fehler. Das Ziel ist ein verlässlicher Wechsel mit dokumentierten Abweichungen. Solange etwa die Kampagnenseite und die PWA entfallen, bleibt eine vollständige Gleichheit beider Shops ausgeschlossen.

## Reihenfolge

| Paket | Ergebnis | Wann | Zuständig |
|---|---|---|---|
| 1 | Zahlung und Bestätigung bleiben erreichbar | Zuerst | Entwicklung |
| 2 | Checkout-Eingaben und Fehlerfälle geprüft | Nach 1 | Entwicklung |
| 3 | Betroffene Links und Integrationen geklärt | Bestandsaufnahme parallel zu 1 möglich | Entwicklung und Betreiber |
| 4 | Vergleich beider Shops im Browser protokolliert | Nach den Änderungen aus 1–3 | Entwicklung und Abnahme |
| 5 | Import und Rückkehr zum alten Shop erprobt | Vor dem Wechsel, unabhängig von 4 vorbereiten | Betreiber und Entwicklung |
| 6 | Wechsel freigegeben, durchgeführt und kontrolliert | Nach 4 und 5 | Betreiber |

Die Reihenfolge und die Freigabekriterien sind Vorschläge. Für eine einzelne Arbeitssitzung genügt der Auftrag „Arbeite Paket 1 aus `docs/parity-fahrplan.md` ab“. Bei jedem Punkt zuerst den Befund nachstellen. Danach Ergebnis, Test oder Browserprotokoll und geprüften Commit am Punkt ergänzen. Lässt sich eine Vermutung widerlegen, den Gegenbeleg festhalten und den Punkt abschließen.

`Q:` steht für `../voenix-shop-kotlin/`. Alle anderen Pfade beziehen sich auf dieses Repo. Vor Paket 4 und erneut vor dem Wechsel beide Commit-Stände vergleichen. Neue Änderungen der Quelle einschließlich Datenbankmigrationen nachziehen oder als bewusste Abweichung festhalten. Den offenen [Punkt 31](parity-todo.md#ohne-paket) nur bei Übernahme des betreffenden Branches in die Quelle neu bewerten.

## Paket 1 · Bestellung und Zahlung absichern

- [x] **1.1 Fehler nach erfolgreicher Bestellung reproduziert.** Mit dem Handler aus `a8f0e5e6` lieferte der Checkout in beiden [neuen Tests](../tests/checkouts.rs#L519) HTTP 500. Der Datenbank-Hook lehnte nur das Speichern der Lieferadresse im Profil eines angemeldeten Kunden ab. In beiden Fällen gab es bereits eine Bestellung und einen geschlossenen Warenkorb. Im bezahlpflichtigen Fall hatte die simulierte Mollie-API die Zahlungs-URL schon geliefert.
- [x] **1.2 Fehlerbehandlung begrenzt.** Auf `d7b090b9` fängt der [Handler](../src/http/handlers/checkouts.rs#L58) nur Fehler beim Merken der Adressen ab. Er protokolliert [technische Fehlerdetails](../src/support/logging.rs) ohne Adressdaten. Die [nächste Shop-Ansicht](../resources/js/layouts/ShopLayout.vue#L72) zeigt den Hinweis einmal auf Deutsch oder Englisch. Beide Tests aus 1.1 erreichen die Bestätigung, einmal nach der Rückkehr von Mollie und einmal [direkt ohne Zahlung](../tests/checkouts.rs#L580).
- [x] **1.3 Gegenproben bestanden.** Auf `d7b090b9` verhindern [ungültige Adressen und fehlender Bestand](../tests/checkouts.rs#L296) weiterhin die Bestellung. Bei [abgelehnter Zahlung](../tests/checkouts.rs#L265) wird die Bestellung storniert und der Warenkorb bleibt aktiv. Die [Profiltests](../tests/checkouts.rs#L628) prüfen beide Haken, jeden einzeln und keinen. Bereits gespeicherte Adressen bleiben erhalten, wenn sie nicht ausgewählt wurden.

### Abnahme

**Bestanden auf `d7b090b9`.** `cargo test --test checkouts a_failed_profile_update` bestätigt in beiden Fällen genau eine Bestellung. Der bezahlpflichtige Fall liefert die bereits erzeugte Mollie-URL und erzeugt keine zweite Zahlung. Der kostenlose Fall führt ohne Mollie zur Bestätigung. Der Kunde muss in keinem der beiden Fälle erneut bestellen.

## Paket 2 · Eingaben erhalten und Fehler verständlich machen

- [x] **2.1 Wechsel zwischen Kasse und Warenkorb.** Auf `412f6097` verloren Gäste und Kunden ihre Eingaben. „Zurück“ zeigte nach einer Mengenänderung den alten Betrag. Auf `c74020f4` hält der [Checkout](../resources/js/stores/shop/checkout.ts) einen Entwurf pro Tab im Arbeitsspeicher, gebunden an Warenkorb und Konto. Die [Browsernavigation](../resources/js/stores/shop/navigation.ts) lädt Warenkorb und Kasse neu. Die im Warenkorb vereinbarten Stückpreise bleiben maßgeblich. Ein vollständiges Neuladen verwirft den Entwurf wie beim Store der Quelle.
- [x] **2.2 Versandländer.** Auf `412f6097` lieferte eine gescheiterte Länderabfrage HTTP 500. Eine leere Liste erschien als Ladefehler. Auf `c74020f4` erhalten Kasse und Profil bei einem Fehler `null`, bei fehlenden Zielen `[]`. Der [erneute Abruf](../resources/js/composables/useShippingCountries.ts) lädt nur `GET /api/countries`. Die [Checkout-Tests](../tests/checkouts.rs#L717) belegen, dass die Formulare erreichbar bleiben. Ohne Versandland entstehen weder Bestellung noch Zahlung. Nach Wiederherstellung erreicht genau eine Bestellung die simulierte Mollie-Seite.
- [x] **2.3 Weitere Ladefehler.** Auf `412f6097` fehlte bei Inertia-Netzfehlern die Rückmeldung. Bei einem dauerhaften Ausfall der Artikelabfrage scheiterte auch die gemeinsame Navigation der Fehlerseite. Auf `c74020f4` laden [Produkte](../src/http/handlers/products.rs) und [Wizard](../src/http/handlers/wizard.rs) ihre Daten beim Rendern. Der [Feature-Test](../tests/storefront.rs#L228) unterbricht die Abfragen für Produkte, Wizard-Artikel, Stile und Bestellungen einzeln. Erstaufruf und Inertia erhalten jeweils HTTP 500 mit der [Shop-Fehlerseite](../resources/js/pages/Error.vue). Nach der Behebung kommen leere Listen mit HTTP 200.
- [x] **2.4 Kontomails.** Eine blockierte Queue ergab auf `412f6097` bei Registrierung und E-Mail-Wechsel HTTP 500. Auf `c74020f4` bleibt der neue Kunde angemeldet und kann den Link erneut anfordern. Bei einem Wechsel zeigt das Profil den Fehler an der neuen Adresse. Scheitert nur der Hinweis an die alte Adresse, bleibt die vorgemerkte Bestätigung gültig. Die [Mailtests](../tests/account_mail.rs) prüfen diese Fälle und die spätere Ablehnung durch Sweego separat. Nach simuliertem HTTP 422 für alle drei Mails schrieb der Worker drei Einträge in `failed_jobs`. Beide Links konnten neu angefordert werden. Die [alte Adresse](../tests/profile.rs#L114) bleibt bis zur Bestätigung gültig.

### Abnahme

**Bestanden auf `c74020f4`.** Der Browserlauf in Chromium nutzte das gebaute Frontend und simulierte Inertia- und API-Antworten. Die Rust-Tests prüfen die Serverantworten separat mit PostgreSQL. Der Vergleich der beiden laufenden Shops folgt in Paket 4.

| Browserfall | Beobachtung |
|---|---|
| Gast und Kunde ändern Lieferadresse, E-Mail und separate Rechnungsadresse, wechseln in den Warenkorb und erhöhen die Menge von eins auf zwei | Nach dem Wechsel zur Kasse, zweimal zurück und zweimal vor blieben alle drei Eingaben erhalten. Die Zwischensumme betrug durchgehend 40 Euro. Geänderte Versandkosten erschienen mit 7 statt 4,90 Euro. Nach einem Verbindungsabbruch blieb die alte Kasse gesperrt. Der erneute Abruf erkannte den ausverkauften Artikel. |
| Abmelden, Konto wechseln, neuen Warenkorb öffnen oder nach der Bestätigung zurückgehen | Keine bearbeiteten Daten aus dem vorigen Einkauf. Die AGB müssen bei erneutem Aufruf der Kasse neu bestätigt werden. |
| Kasse und Profil auf Deutsch und Englisch mit leerer Liste, Abfragefehler, HTTP 500 und Verbindungsabbruch | Unterschiedliche Hinweise für fehlende Ziele und Ladefehler. Die Wiederholung behielt beide Adressen. Nach erfolgreicher Abfrage waren Speichern und Bestellen wieder möglich. Ein Klick löste genau einen Checkout-POST aus. |
| Produkte, Wizard und Bestellhistorie direkt und per Inertia aufrufen | Ohne erste HTML-Antwort bietet nur der Browser ein Neuladen an. Bei HTTP 500 im Shop hilft „Erneut laden“. Bei Inertia blieben die bisherige Ansicht und Eingaben bei Netzfehler, HTTP 500 und 502 erhalten. Jeder Klick wiederholte nur den GET mit seinen Parametern, einschließlich `?start=upload`. Leere Artikel-, Stil- und Bestelllisten zeigten ihre eigenen Texte. Keine Bildgenerierung oder Bestellung wurde wiederholt. |

**Entscheidung zu Kontomails.** Der asynchrone Versand reicht aus. Anders als `Q:backend/src/modules/account/mails.ts` wartet der Shop nicht auf die Annahme durch den Anbieter. Die Hinweise bestätigen nur die Vormerkung und erklären den erneuten Versand. Endgültige Fehler sind im Worker-Log und über [`queue:failed`](deployment.md#queue-worker) sichtbar. Die Operations-Befunde für die Bestellmail-Outbox erfassen diese Fehler nicht.

## Paket 3 · Kompatibilität nach tatsächlicher Nutzung

- [x] **3.1 Externe Aufrufer erfasst.** Laut Betreiber werden keine alten externen Aufrufer mehr benötigt (12.12.2026). Für gespeicherte Links zum Admin- und Lieferantenbereich gelten die Weiterleitungen aus 3.3. Die folgenden Aufrufe beziehen sich auf die Quelle `e7347004` und das Ziel `6705c8a0`.

| Nutzer und Zweck | Bisher | Neuer Aufruf und Beleg |
|---|---|---|
| Entwicklung, Beispielkatalog | `Q:scripts/seed-catalog.mjs` mit `/api/auth/login`, `/api/antiforgery/token` und JSON unter `/api/admin/…` | Auf einer frisch migrierten Entwicklungsdatenbank einmal `laravel db:seed`. Der [Shoptest](../tests/storefront.rs#L208) findet drei Tassen und drei Stile mit Preisen. Der Seeder legt auch Testkonten an. |
| Admin, Shop-MCP | `/api/mcp` mit Werkzeugpfaden wie `/api/admin/countries`, Listen als JSON-Arrays | `POST /api/mcp` mit neuem Bearer-Token und Pfaden wie `/admin/countries`. [Lesen und Ändern](../tests/mcp.rs#L312) siehe 3.2. |
| Entwicklung, direkter SPOD-Zugriff | Lokaler Stdio-Server `Q:spod-mcp/src/index.ts` | Unverändert separat. In einer Kopie mit `bun.lock` bestanden alle zwölf Tests mit simulierten HTTP-Antworten. `spod_read` und `spod_write` erreichen die Partner-API direkt. In Produktion ist Schreiben standardmäßig ausgeblendet. |
| Alle Besucher, Katalogbilder | `/api/images/public/{breite}/{pfad}` | `/api/images/{breite}/{pfad}` liefert [das Bild in der gewählten Breite](../tests/images.rs#L195). |
| Besitzer und Admins, Druckbilder | `/api/images/guest/{breite}/{id}` bzw. `/api/images/private/{breite}/print-images/{datei}` | [Zugriffstest](../tests/images.rs#L288) für `/print-images/{breite}/{id}` und `/admin/print-images/{breite}/{datei}`. Alte Gast-Cookies verlieren ihre Zuordnung. |
| Lieferanten, Anmeldung und Aufträge | `/supplier/jobs` mit JSON aus `/api/supplier/me` und `/api/supplier/production-jobs` | [Einladung und Anmeldung](../tests/supplier_logins.rs#L34), dann [Lieferantenportal](../tests/session.rs#L41) unter `/supplier/production-jobs`. Die Inertia-Seite enthält den Namen und nur die eigenen Aufträge. |
| Lieferanten, PDF und Versand | `GET /api/supplier/production-jobs/{id}/pdf` und `POST …/{id}/ship` | [PDF](../tests/production.rs#L281) über `GET /production-jobs/{id}/document`, [Versand](../tests/production.rs#L199) über `POST /production-jobs/{id}/shipment`. Ein fremder Lieferant erhält jeweils 404. |

- [x] **3.2 Shop-MCP geprüft.** Auf `6705c8a0` liefert [admin_endpoints](../tests/mcp.rs#L150) für `/admin/countries` die vier passenden Einträge mit Methoden, Pfaden und Formaten. Mit Test-Token lieferte `admin_read` HTTP 200 mit Inertia-Komponente und `props.countries`. Ein PUT per `admin_write` speicherte 875 Cent Versandkosten und lieferte HTTP 302. Bei −1 Cent kamen HTTP 422 und der Feldfehler für `shipping_cost_cents`. Die 875 Cent blieben erhalten.

  **JSON-Schemas ergänzt auf `46b1d85a`.** Wie in der Quelle bleibt die Übersicht ohne Filter kompakt. Mit `{"path":"/admin/countries"}` liefert [admin_endpoints](../src/support/mcp.rs#L301) zusätzlich die Eingabeschemas für POST und PUT/PATCH. GET und DELETE für Länder haben keinen Body. Der [Routentest](../tests/mcp.rs#L150) prüft alle 34 JSON-Einträge auf gültige Schemas und auflösbare Verweise. Bei [Ländern](../tests/mcp.rs#L312), [Prompts](../tests/mcp.rs#L523), [Rabatten](../tests/mcp.rs#L559) und [Tassen](../tests/mcp.rs#L593) stimmen die geprüften gültigen und ungültigen Beispiele mit `admin_write` überein. Datenbankabhängige Regeln prüft weiter der Shop.

  **Zugriff auf Lieferantenkonten korrigiert.** Auf `45598beb` lieferte die Lieferantenliste über MCP auch die verknüpften Benutzerkonten. Auf `6705c8a0` lädt der [Handler](../src/http/handlers/admin/suppliers.rs#L58) die Konten nur für eine Admin-Sitzung. Der [Regressionstest](../tests/mcp.rs#L364) prüft MCP, direkten Bearer-Zugriff und Sitzung. Für Bestellliste, Details, Produktions-PDFs, Produktionsziele, Tokenverwaltung und das Anlegen von Lieferantenzugängen erhält das Werkzeug HTTP 401.

- [x] **3.3 Alte Lesezeichen weitergeleitet.** Auf `45598beb` lieferten Stichproben für Gutscheine, Tasseneditor und Lieferantenportal HTTP 404. Auf `162928ff` leitet die [Middleware](../src/http/middleware/mod.rs#L124) GET-Anfragen an die folgenden alten Seiten mit HTTP 301 direkt zum aktuellen Ziel weiter. Sie erhält die Abfrageparameter und bei den Editoren die Artikel-ID. Die [Tests](../tests/static_pages.rs#L168) prüfen die Zuordnung sowie die Beschränkung auf GET. Anmeldung und Rollenprüfung bleiben am Ziel aktiv.

  Die früheren Kurzpfade für Kategorien, Lieferanten und Mehrwertsteuersätze führten bereits in der Quelle zur jeweiligen Liste. API- und Bildpfade sind von den Weiterleitungen ausgenommen. Offene Bestätigungs- und Reset-Links müssen neu angefordert werden.

| Alter Pfad | Neuer Pfad |
|---|---|
| `/admin/coupons` | `/admin/promotions` |
| `/admin/articles/mugs` | `/admin/mugs` |
| `/admin/articles/mugs/new` | `/admin/mugs/create` |
| `/admin/articles/mugs/{id}/edit` | `/admin/mugs/{id}/edit` |
| `/admin/articles/spod` | `/admin/spod-articles` |
| `/admin/articles/spod/{id}/edit` | `/admin/spod-articles/{id}/edit` |
| `/admin/articles/categories` | `/admin/article-categories` |
| `/admin/articles/categories/new`, `/admin/articles/categories/{id}` | `/admin/article-categories` |
| `/admin/prompts/categories` | `/admin/prompt-categories` |
| `/admin/prompts/slots` | `/admin/prompt-slots` |
| `/admin/prompts/new` | `/admin/prompts/create` |
| `/admin/suppliers/new`, `/admin/suppliers/{id}` | `/admin/suppliers` |
| `/admin/vat/new`, `/admin/vat/{id}` | `/admin/vat` |
| `/admin/logistics` | `/admin/production-jobs` |
| `/admin/logistics/destinations` | `/admin/production-destinations` |
| `/admin/logistics/spod-simulation` | `/admin/spod-simulations` |
| `/admin/magic-coins` | `/admin/magic-coin-requests` |
| `/admin/images/orphans` | `/admin/orphan-images` |
| `/supplier/jobs` | `/supplier/production-jobs` |

- [x] **3.4 Admin-Bedienung geprüft.** In Chromium am laufenden Shop auf `6705c8a0` mit gebautem Frontend und separater PostgreSQL-Datenbank fanden `11000` und `ORD-11000` unter zwei Testbestellungen genau dieselbe Bestellung. Beide Eingaben führten zu `/admin/orders?order=11000`. Die Detailseite ließ sich öffnen und neu laden. Beide Downloads enthielten auf der ersten Seite die richtige Lieferadresse und auf allen Seiten die Bestellnummer.

  | Download | Geprüfter Inhalt |
  |---|---|
  | `ORD-11000-supplier-1.pdf` | Zwei Seiten, eine Druckseite mit SKU-1 und rotem Motiv, Zähler 1/1. |
  | `ORD-11000-supplier-2.pdf` | Drei Seiten, zwei Druckseiten mit SKU-2 und blauem Motiv, Zähler 1/2 und 2/2. |

  Die Prüfung mit PDF.js umfasste Text und eingebettete Bilddaten. Der [Feature-Test](../tests/production.rs#L596) entfernt zusätzlich das erste Druckbild. Nur der erste Download scheitert. Für diesen Ablauf genügen der Abruf auf der Detailseite und das Neuladen im Browser. Direktabruf aus der Liste und separate Aktualisieren-Schaltflächen entfallen.

### Abnahme

**Bestanden auf `6705c8a0`.** Nachträge zu den MCP-Schemas auf `46b1d85a` und zu den Weiterleitungen auf `162928ff` geprüft. Kein benötigter Altclient ist offen. Die Zugangsprüfungen liefen mit Testkonten. Der Vergleich beider Lieferantenportale folgt in B7.

## Paket 4 · Vergleich im Browser

**Durchlauf vom 12.12.2026.** Quelle `e7347004` (V50), Ziel `5eadcff5` mit der unten beschriebenen Änderung am Entwicklungsprofil. Seit dem Ausgangsvergleich gab es in der lokalen Quelle keine neuen Commits oder Migrationen. Der Branch aus [Punkt 31](parity-todo.md#ohne-paket) ist weiterhin nicht in `main`. Seit `162928ff` änderte sich im Ziel vor dem Lauf nur die Dokumentation.

Playwright steuerte Chromium 158 mit gebauten Frontends, getrennten Sitzungen und blockierten Service Workern. Beide Server liefen lokal mit je einer eigenen PostgreSQL-19-Datenbank. Dieselben synthetischen V50-Daten kamen in die Quelle und per `legacy:import` ins Ziel. Die Bestellnummern unten gelten für beide Datenbanken. Eine dritte Datenbank diente den Rust-Tests.

In temporären Kopien zeigten die Anbieter- und Bildabrufe auf lokale HTTP-Fakes für fal.ai, Mollie, Sweego und Spreadconnect. Ein lokaler SFTP-Server nahm die Produktionsdateien an. Der Bilddienst gab ein Testbild zurück. Geprüft sind Modellwahl, Verarbeitung und Coin-Verbrauch. Die Bildqualität der Anbieter, echte Zahlungen und die Zustellung an reale Postfächer waren nicht Teil des Laufs.

| Fall | Ablauf und erwartetes Ergebnis | Ergebnis |
|---|---|---|
| B1 Konto | Registrieren, Bestätigungslink in zweiter Sitzung öffnen, anmelden, Passwort zurücksetzen und E-Mail ändern. | Bestanden. Die Quelle bestätigte direkt, das Ziel nach Anmeldung in der zweiten Sitzung. Bei abgelaufenem Reset-Token verweigerte die Quelle das Speichern mit HTTP 400, das Ziel bot beim Öffnen einen neuen Link an. In beiden Shops funktionierten der neue Link und die Anmeldung mit neuem Passwort. Beim E-Mail-Wechsel genügte in der Quelle das Öffnen, im Ziel folgte „Änderung bestätigen“. Beide Konten hatten danach die neue Adresse. [Kontotests](../tests/profile.rs) |
| B2 Gestaltung | Foto hochladen, zuschneiden, Tasse und Shirt generieren, Text im Editor ergänzen und in den Warenkorb legen. | Nach Korrektur des Entwicklungsprofils bestanden. Die Fakes erhielten für die Tasse Nano Banana 2 mit 16:9 und für das Shirt GPT Image mit 1024 × 1024 Pixeln. Der [Coin-Bestand](../tests/generated_images.rs#L42) sank beim Gast von 10 auf 9 auf 8, beim Testkunden von 5 auf 3. Keine weitere Abbuchung beim Einlegen. |
| B3 Gast und Kunde | 10 % Rabatt anwenden, Deutschland auf Österreich umstellen, Liefer- und Rechnungsadresse bearbeiten, im Warenkorb die Tassenmenge verdoppeln und zur Kasse zurückkehren. | Bestanden für 11000 und 11002. Mit je einem Artikel wechselte der Versand von 4,90 auf 6,90 € und die Summe von 45,79 auf 47,59 €. Ohne Telefon blieb die Kasse mit Feldhinweis offen. Liefername, E-Mail, Telefon und abweichender Rechnungsname blieben beim Wechsel erhalten. Danach 65,97 + 6,90 − 7,29 = 65,58 €. [Checkout-Test](../tests/checkouts.rs#L352) |
| B4 Zahlung | Kostenlos bestellen, zahlen, abbrechen und neu starten. Webhook doppelt senden oder auslassen. | Bestanden. Beim Abbruch blieb 11000 offen. Nach Neustart und zwei identischen Webhooks mit HTTP 200 gab es zwei Zahlungsversuche, eine Einlösung, ein `ORDER_PAID`, eine angenommene Bestätigung und je einen Auftrag für SFTP und SPOD. Bei 11002 fehlten Webhook und Rückkehr zum Shop. In beiden Datenbanken wurde der offene Versuch auf ein Alter von 25 Minuten gesetzt. Beide Worker erkannten die Zahlung per [Abgleich](../tests/payments.rs#L156) mit Ursache `RECONCILIATION`. Gleiche Zähler bei nur einem Versuch. 11001 kam ohne Mollie aus. |
| B5 Bestellung | Bestelllink ohne Anmeldung öffnen, Rechnung laden, nachbestellen, neu gestalten und fehlendes Druckbild prüfen. | Bestanden mit der unten belegten Centabweichung. Der Mail-Link zeigte in einer frischen Sitzung nur 11000 ohne Änderungsmöglichkeit. Rechnung 11002 aus der Bestellhistorie geladen. Aus 11003 entstand per „Nochmal kaufen“ die Bestellung 11004. „Nochmal designen“ öffnete die richtige Tasse. Bei vorübergehend entferntem Original entstand keine Warenkorbposition. „Neues Bild hochladen“ führte in beiden Shops zum passenden leeren Editor. [Bestelltests](../tests/orders.rs) |
| B6 Admin | Zahlung nachprüfen, manuell als bezahlt markieren und stornieren. Historie und Produktionsstopp prüfen. | Bestanden. Für 11004 meldete die Nachprüfung `PENDING` und `OPEN`. Nach dem Neuladen zeigten die Historien `ADMIN #1`, `MANUAL` und beide eingegebenen Gründe „P4 Gutschrift“ und „P4 Stopp“. Der Produktionswunsch trug einen Stoppzeitpunkt. Auch nach weiteren Worker-Läufen gab es keinen Job für 11004. [Statustests](../tests/order_statuses.rs#L73) |
| B7 Lieferant | Eigenen Auftrag öffnen, PDF prüfen, Versand melden und Zugriff mit zweitem Lieferanten versuchen. | Bestanden. PDF.js fand in beiden PDFs zu 11000 die Testlieferadresse auf Seite 1, danach zwei Druckseiten mit je einem Bild, der richtigen Tasse und den Zählern 1/2 und 2/2. Der zweite Lieferant hatte eine leere Liste und erhielt beim PDF-Abruf HTTP 404. Nach der DHL-Meldung stand der Job unter `SHIPPED`. Je eine Versandmail enthielt die eingegebene Sendungsnummer. [Versandtest](../tests/production.rs#L199) |
| B8 Betrieb | SPOD-Katalog synchronisieren, Bestand abgleichen, Zustellfehler auslösen und von der Warnung bis zur Wiederaufnahme verfolgen. | Bestanden. Zunächst lehnten beide Shops die HTTP-Bildadresse des Fakes ab. Mit HTTPS-Bildreferenzen meldeten beide Admin-Seiten einen aktualisierten Artikel, null Fehler und die Warnung `EXAMPLE_IMAGE_REPLACED`. Druckbereich `MEDIUM_FRONT`, Breite 48,75 %, Höhe 65 %. Bis zum [Bestandsabgleich](../tests/spod_stock.rs#L18) bot nur die Quelle die neue Größe L mit unbekanntem Bestand an. Danach zeigten beide Shops M und L mit Beständen von 11 und 7 in der Datenbank. Die Mail zu 11001 kam nach dem Ausfall genau einmal an. |

### Einkäufe in Chromium

Jede Zeile umfasst Gestaltung, Warenkorb, Kasse und Bestätigung in beiden Shops. Die Mobilprüfung nutzte Touch-Emulation bei 390 × 844 CSS-Pixeln, der Desktop 1440 × 960. Die Beträge stimmen in der Kasse, in beiden Datenbanken und bei zahlungspflichtigen Bestellungen mit dem Mollie-Aufruf überein.

| Bestellung | Ansicht und Sprache | Einkauf | Gesamt je Shop |
|---|---|---|---:|
| 11000 | Desktop, Deutsch | Gast, zwei Tassen und ein Shirt, Zahlungsneustart | 65,58 € |
| 11001 | Mobil, Englisch | Gast, eine Tasse, 100 % einschließlich Versand | 0,00 € |
| 11002 | Desktop, Englisch | Kunde, zwei Tassen und ein Shirt, nachträglicher Zahlungsabgleich | 65,58 € |
| 11003 | Mobil, Deutsch | Kunde, eine Tasse, 10 % einschließlich Versand | 22,40 € |
| 11005 | Mobil, Englisch | Gast, drei Tassen und vier Shirts nach Katalog-Sync | 153,75 € |

### Befunde und Gegenproben

**B2 · Zeitüberschreitung im Entwicklungsprofil.** Auf `5eadcff5` brach `POST /cart/items` mit den WebP-Druckbildern des Editors nach 30 Sekunden mehrfach mit HTTP 503 ab. Für 11000 bis 11004 waren zunächst mehrere Bildbibliotheken optimiert. Für den Upload genügte in Paket 4 Stufe 3 für `image-webp` und `libwebp-sys`. Beim erneuten mobilen Einkauf 11005 dauerten die Uploads für Tasse (4000 × 1905) und Shirt (3000 × 4000) 4,92 und 7,55 Sekunden. Beide lieferten HTTP 302 zum Warenkorb. Das Zeitlimit und das Release-Profil blieben unverändert. Der [Uploadtest](../tests/images.rs#L103) prüft, dass die Druckauflösung erhalten bleibt. Die Verkleinerung der gespeicherten Druckbilder wurde in [Paket 5](#dateiabgleich-mit-der-v49-kopie) separat geprüft.

**B5 · Rechnungen.** PDF.js las die Beträge der heruntergeladenen Rechnungen. Für 11005 lief der Abruf mit dem jeweiligen Gast-Cookie über den Rechnungsendpunkt. Der [Zielcode](../src/support/invoice.rs#L56) verteilt die Differenz aus Versand und Rabatt einmal, `Q:backend/src/modules/order/invoice.ts` verteilt beide Posten getrennt. Bei 11005 ordnet das Ziel dem Satz von 19 % netto einen Cent mehr und dem Satz von 7 % einen Cent weniger zu. Steuerbeträge und Gesamtsumme beider Beispiele stimmen exakt. Gemäß [Entscheidung E5 zu Punkt 22](parity-todo.md#paket-4--bestellung-mail-produktion) bleibt die Rundungsregel erhalten. Beide Beispiele sind synthetisch.

| Rechnung | Stand | Netto 19 % | MwSt. 19 % | Netto 7 % | MwSt. 7 % | Gesamt |
|---|---|---:|---:|---:|---:|---:|
| 11002 | Beide | 33,39 € | 6,35 € | 24,15 € | 1,69 € | 65,58 € |
| 11005 | Quelle | 47,26 € | 8,98 € | 91,13 € | 6,38 € | 153,75 € |
| 11005 | Ziel | 47,27 € | 8,98 € | 91,12 € | 6,38 € | 153,75 € |

**B8 · Mailfehler und Wiederaufnahme.** Der Sweego-Fake lehnte die Bestätigung zu 11001 mit HTTP 503 ab. Für die Prüfung wurde der Eintrag in beiden Datenbanken auf über eine Stunde zurückdatiert. Beide Admin-Seiten zeigten nach drei Versuchen `EMAIL_STALLED` mit `PROVIDER_HTTP_503`. Je Shop nahm der Fake genau eine Alarmmail für diesen Befund an. Nach Behebung des Fehlers wurde der nächste Versuch sofort fällig gestellt. Die Quelle verschickte denselben Eintrag beim fünften, das Ziel beim vierten Versuch erfolgreich. Unter „Resolved in the last 7 days“ erschien der Befund um 09:51 Uhr in der Quelle und um 09:55 Uhr im Ziel. Der getrennte Befund `SUPPLIER_WITHOUT_DESTINATION` gehörte zum zweiten Testlieferanten ohne Versandziel.

Der Schlussabgleich beider Datenbanken mit den Anbieterprotokollen ergab je Shop sechs Bestellbestätigungen einschließlich der später stornierten 11004, fünf SFTP-Aufträge und drei bestätigte SPOD-Aufträge. Keine Bestellung löste dieselbe Bestätigung oder denselben Produktionsauftrag zweimal aus.

### Bereits entschiedene Unterschiede

Die [Entscheidungen der Portierung](porting-todo.md#entscheidungen) und die [belassenen Abweichungen](parity-todo.md#geprüft-und-belassen) bilden die Vergleichsgrundlage. Dazu gehören die entfallene PWA und Royal-Dog-Seite, die Anmeldung vor Kontobestätigung, kürzere Linklaufzeiten, abweichende Drosselung, die Gast-Bestellhistorie und ausgeblendete SPOD-Varianten ohne bekannten Bestand. Bei Rechnungen mit mehreren Steuersätzen, Versand und Rabatt die Cent-Verteilung separat vergleichen. Den Gesamtbetrag immer exakt abgleichen.

### Abnahme der Codeänderungen

**Bestanden auf `5eadcff5` mit den Änderungen aus Paket 4.** Alle 425 Rust-Tests liefen mit der separaten Testdatenbank erfolgreich, darunter die neuen Fälle für den WebP-Upload und die Kasse mit zwei Steuersätzen, Versandrabatt und SPOD-Telefonpflicht. Auch alle weiteren Prüfungen der [CI](../.github/workflows/ci.yml) bestanden lokal.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
npm run types:check
npm run check
npm run build
```

## Paket 5 · Generalprobe mit einer Datenkopie

**Lokale Generalprobe am 12.12.2026 bestanden.** Quelle `e7347004`, Ziel `5703a1d5` mit erweitertem Importtest. Beide Läufe verwendeten dieselben synthetischen V50-Daten. Die Messwerte gelten für diese Kopie. Die Ergebnisse für den später bereitgestellten [V49-Produktivdump](#nachtrag-zur-datenkopie) sind separat aufgeführt.

- [x] **5.1 Versionsstand.** Die [Anleitung](deployment.md#umstieg-von-der-typescript-version) nannte nur V48. Die zehn bisherigen Importtests deckten V48 und V50 ab. Der [elfte Test](../tests/legacy_import.rs#L278) stellt V49 mit Stornierung und altem Modell her. Der Import ersetzt das unbekannte Modell durch Nano Banana 2. V49 und V50 behalten Status, Notiz und den exakten Stoppzeitpunkt. Bei V50 bleibt GPT Image ausgewählt. Der Importer brauchte keine Änderung.
- [x] **5.2 Isolation.** PostgreSQL 18.7 auf localhost, getrennte Datenbanken für Quelle, Tests und beide Ziele. Quellmigrationen bis V50 mit dem TypeScript-Backend ausgeführt, den [Testbestand](../tests/fixtures/legacy_data.sql) um eine offene und eine stornierte Bestellung, Kontolinks und ein Test-Token ergänzt. Der alte Renderer erzeugte das Produktions-PDF. Während der Kopie blieben Datenbank und Dateien unverändert. Keine Worker, Scheduler, öffentlichen Webhooks oder Live-Zugangsdaten. Anbieteraufrufe der Quelle waren durch Testadapter gesperrt. Im Ziel liefen nur die unten genannten lokalen Prüfungen mit Dummy-Konfiguration.
- [x] **5.3 Abgleich.** Vor jedem Import Zielverbindung, 31 Migrationen, leere Benutzer- und Bestelltabellen und V50 im eingespielten Schema geprüft. Jeweils neuer Dump und frisches Dateiverzeichnis. Beide Läufe ergaben dieselben 41 Tabellenzahlen, insgesamt 62 Zielzeilen und keine Importwarnung. Das eingespielte Schema war nach dem Import entfernt. Alle acht Stichproben bestanden zweimal.
- [x] **5.4 Verluste.** Die [Zählung](deployment.md#verluste-vor-dem-import-zählen) ergab einen aktiven Gastkorb und ein Gastguthaben mit drei Coins. Die Daten bleiben gespeichert, das alte Cookie ordnet sie nicht mehr zu. Von drei Warenkorbpositionen entfiel eine ohne Druckbild. Von zwei Betriebsbefunden entfiel der Mail-Befund. Keine offenen oder endgültig gescheiterten Mails. Je ein offener Bestätigungs-, Reset- und E-Mail-Wechsel-Link und ein MCP-Token wurden nicht übernommen. Die alte Testsitzung zeigte im Ziel keine Bestellungen. Aktive Sitzungen und Passwörter über 72 Bytes sind aus dem Dump nicht zählbar. [Nutzerhinweise und Tokenwechsel](deployment.md#vorbereitung-für-support-und-mcp) sind vorbereitet.
- [x] **5.5 Rückkehr.** Vor der ersten Anmeldung im Ziel leitete ein lokaler Proxy denselben Host von der Quelle über Wartung zum schreibgeschützten Ziel und wieder zurück. Während der Wartung kam HTTP 503, ebenso beim gesperrten Webhook-Test. Nach dem Stopp des Ziels und Neustart des alten HTTP-Dienstes antworteten Bereitschaft, Länderliste im alten Format und die alte Sitzung mit HTTP 200. Der erneute Quelldump war bis auf den zufälligen `psql`-Schutzschlüssel identisch. [Rückschaltung und Zuständigkeiten nach Schreibzugriffen](deployment.md#rückschaltung) sind dokumentiert.

### Stichproben nach dem Import

| Fall | Ergebnis in beiden Zielen |
|---|---|
| Kundenlogin | Bisheriges Passwort akzeptiert, Hash auf bcrypt umgestellt. Die Historie zeigt 11000, 11001 und 11002. |
| Bestelllink | Der ursprüngliche Link öffnete ohne Anmeldung 11000 mit 24,89 €. |
| Rechnung | PDF.js las auf der Rechnung 11000 die Bestellnummer und 24,89 €. Für die offene 11001 kam HTTP 404. |
| Druckbild | Die Kundin erhielt das WebP mit 400 × 180 Pixeln. Mit alter Sitzung und beim fremden Gastbild kam HTTP 404. |
| Produktions-PDF | Lieferant erhielt für Job 1 das bytegleiche PDF der Quelle. PDF.js fand die Lieferadresse, danach eine Druckseite mit Bild, CM-1 und 1/1. Die Kundin erhielt HTTP 404. |
| Offene Zahlung | 11001 blieb `PENDING`. Im Admin stimmten Mollie-ID, `OPEN` und 2.489 Cent. Kein neuer Zahlungsversuch. |
| Stornierung | 11002 blieb `CANCELLED` mit „P5 Stopp“, Stopp am 12.02.2025 um 08:00 UTC und ohne Job. |
| Bildmodell | Im Admin stand am übernommenen Prompt weiterhin `openai/gpt-image-2.6/sunburst/edit`. |

**Gegenprobe zum Druckbild.** Das lokale Zugriffslog von Laravel Rust 0.1.4 meldete beim Dateistream 499. Der Client erhielt in beiden Läufen HTTP 200 und das vollständige WebP. Auch bei zwei weiteren Abrufen entsprachen die 224 empfangenen Bytes der `Content-Length` und dem Cache-Inhalt. Das lokale Log behält 499, wenn der Stream beim letzten Lesen kein Ende signalisiert. Die Prüfung stützt sich hier auf die empfangene Datei.

Zusätzlich lieferte das alte Token in der Quelle HTTP 200 und im Ziel HTTP 401. Ein im Ziel ausgestelltes Test-Token erreichte `tools/list` mit HTTP 200, nach Widerruf HTTP 401. Die Ziel-Queue und die Mail-Outbox blieben leer.

### Tabellen und Dateien

Die [Zählprüfung](../src/console/legacy_import.rs) berücksichtigt die beiden ausgelassenen Zeilen aus 5.4. Die Zahlen gelten je Tabelle und Lauf.

| Zeilen | Zieltabellen |
|---:|---|
| 8 | `countries` |
| 6 | `order_events` |
| 4 | `users`, `carts` |
| 3 | `prices`, `orders`, `order_items` |
| 2 | `production_destinations`, `magic_coin_balances`, `print_images`, `cart_items`, `payments`, `production_requests` |
| 1 | `vats`, `suppliers`, `article_categories`, `mugs`, `mug_variants`, `spod_articles`, `spod_appearances`, `spod_size_measurements`, `spod_variants`, `prompt_categories`, `prompt_slots`, `prompt_slot_variants`, `prompts`, `prompt_prompt_slot_variant`, `promotions`, `production_jobs`, `production_job_items`, `production_deliveries`, `operations_findings` |
| 0 | `article_subcategories`, `spod_images`, `prompt_subcategories`, `magic_coin_requests`, `magic_coin_request_blocks`, `promotion_reservations`, `promotion_redemptions`, `production_spod_orders`, `production_spod_designs` |

Alle relativen Dateinamen und SHA-256-Prüfsummen stimmten nach der [Ordnerzuordnung](deployment.md#ablauf) überein. Vier Dateien mit zusammen 20.313 Bytes.

| Zielordner | Quelle | Ziel |
|---|---:|---:|
| `public/article-subcategory-example-images` | 0 | 0 |
| `public/mug-variant-example-images` | 1 | 1 |
| `public/spod-listing-images` | 0 | 0 |
| `public/spod-mockups` | 0 | 0 |
| `public/spod-size-charts` | 0 | 0 |
| `public/prompt-example-images` | 0 | 0 |
| `private/print-images` | 2 | 2 |
| `private/production-artifacts` | 1 | 1 |

### Messzeiten und Wartungsfenster

| Schritt | Lauf 1 | Lauf 2 |
|---|---:|---:|
| Vorab migrieren | 2,904 s | 3,497 s |
| Dump und Einspielen (137.014 Bytes) | 2,187 s | 2,266 s |
| `legacy:import` mit automatisierter Eingabe des Testschlüssels | 2,378 s | 2,015 s |
| Dateien lokal packen, entpacken und verteilen | 0,124 s | 0,095 s |
| Dateien abgleichen | 0,405 s | 0,523 s |
| HTTP-, Datenbank- und PDF-Prüfungen | 24,010 s | 20,815 s |
| **Summe ohne Vormigration und Rückkehr** | **29,104 s** | **25,714 s** |
| Rückkehr zur Quelle | 1,815 s | bereits geprobt |

Für die lokale Kopie reicht rechnerisch eine Minute für die gemessenen Schritte einschließlich Rückkehr und Reserve. Die V50-Kopie ist zu klein für eine belastbare Produktionszeit. Vor Paket 6 mit produktionsnahen Mengen messen. Für das Fenster die langsamste Summe aus Sicherung, Übertragung, Import und Prüfung zuzüglich Dienstwechsel, manueller Freigabe und Rückkehrreserve ansetzen. Den spätesten Abbruchzeitpunkt um die Rückkehrreserve vor das Ende des Fensters legen. Öffentliche Domain, Sliplane und externe Übertragung waren nicht Teil der lokalen Probe.

**Tests.** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` und `cargo test` mit 426 Tests bestanden. Nach Ergänzung der Statusprüfung liefen alle elf Importtests erneut erfolgreich.

### Nachtrag zur Datenkopie

**12.12.2026 · TypeScript V49 zweimal importiert.** Der neue Dump stammt aus dem TypeScript-Shop. Namen und Prüfsummen aller 48 eingetragenen Migrationen bis V49 stimmen mit `e7347004` überein. Der genaue Produktivcommit ist unbekannt. Der erste Dump gehörte zum Go-Shop v1 mit Migration 40. Der Importer lehnte ihn zu Recht ab. Für den Wechsel gilt die TypeScript-Kopie.

Beide Läufe verwendeten dasselbe PostgreSQL-Archiv (371.020 Bytes) und jeweils eine frisch migrierte, leere Zieldatenbank auf PostgreSQL 18.7. Datenbankzugriff nur über einen privaten Unix-Socket, ausgehende Verbindungen gesperrt, Worker und Scheduler aus. Beide Produktionsziele (SFTP und SPOD) mit dem bisherigen Schlüssel geöffnet und mit einem temporären `APP_KEY` neu verschlüsselt.

| Schritt | Lauf 1 | Lauf 2 |
|---|---:|---:|
| 31 Zielmigrationen | 1,620 s | 1,818 s |
| Archiv wiederherstellen | 0,948 s | 1,077 s |
| `legacy:import` | 1,593 s | 1,716 s |

**Abgleich.** Je 4.656 Zeilen in 41 Tabellen, keine Importwarnung. Die Zeilenzahlen stimmten je Tabelle überein. Ein unabhängiger Prüfsummenvergleich über 26 Datengruppen ergab nach den vorgesehenen Umwandlungen keine Unterschiede. Er umfasste unter anderem Konten und Passwort-Hashes, Bestelllinks, Adressen, Beträge, Zahlungen, Ereignisse, Produktionsaufträge, Dateiverweise und die Bestellnummernsequenz. Das Quellschema war danach im Ziel entfernt.

- Fünf Konten, sechs Bestellungen (zwei bezahlt, drei storniert, eine ausstehend), sieben Positionen mit Druckbildverweis und 25 Ereignisse. Von fünf Zahlungen waren zwei bezahlt und drei abgelaufen. Auch bei der ausstehenden Bestellung war die Zahlung abgelaufen. Die Stichprobe mit offener Zahlung war daher nur mit V50 möglich.
- Vier Statusnotizen, zwei Produktionsstopps und vier Produktionsaufträge blieben erhalten. Alle 94 Prompts erhielten beim Modellabgleich Nano Banana 2.
- Auf einer weiteren Kopie alle sechs ursprünglichen Bestelllinks ohne Anmeldung auf Status und Betrag geprüft. Für die vier Konten mit Bestellungen temporäre Testadressen und Testpasswörter im alten Hashformat gesetzt. Anmeldung, Umstellung auf bcrypt und persönliche Historien stimmten. PDF.js bestätigte Nummern und Summen beider Rechnungen. Alle 22 Zugriffe auf fremde oder unbezahlte Rechnungen ergaben HTTP 404. Der Admin zeigte beide Produktionsziele, die Bestellungen, Notizen und Stopps. Queue und Mail-Outbox blieben leer.
- **Folgen des Wechsels.** Die zwei aktiven Gastkörbe sind leer. Neun Gastguthaben mit zusammen 85 Coins bleiben gespeichert, verlieren aber die Zuordnung über das alte Cookie. Keine ausgelassenen Warenkorbpositionen oder Mail-Befunde, keine offenen oder endgültig gescheiterten Mails und keine offenen Kontolinks. Drei MCP-Tokens müssen nach dem endgültigen Import ersetzt werden. Die [Nutzerhinweise](deployment.md#vorbereitung-für-support-und-mcp) gelten auch hier.

<details>
<summary>Zeilenzahlen je Zieltabelle in beiden V49-Läufen</summary>

| Zeilen je Tabelle | Zieltabellen |
|---:|---|
| 1.751 | `spod_variants` |
| 1.412 | `spod_images` |
| 389 | `spod_size_measurements` |
| 384 | `spod_appearances` |
| 174 | `prices` |
| 94 | `prompts` |
| 90 | `prompt_prompt_slot_variant` |
| 63 | `spod_articles` |
| 62 | `mug_variants` |
| 29 | `article_subcategories` |
| 25 | `order_events` |
| 17 | `mugs` |
| 15 | `magic_coin_balances` |
| 13 | `prompt_categories`, `prompt_subcategories`, `print_images` |
| 11 | `operations_findings` |
| 10 | `article_categories` |
| 9 | `carts` |
| 8 | `countries`, `cart_items` |
| 7 | `order_items` |
| 6 | `prompt_slots`, `orders` |
| 5 | `prompt_slot_variants`, `users`, `payments` |
| 4 | `promotions`, `production_requests`, `production_jobs`, `production_job_items` |
| 3 | `promotion_redemptions`, `production_deliveries` |
| 2 | `vats`, `suppliers`, `production_destinations`, `magic_coin_requests` |
| 1 | `production_spod_orders`, `production_spod_designs` |
| 0 | `magic_coin_request_blocks`, `promotion_reservations` |

</details>

**Betriebsbefunde geklärt (12.12.2026).** Von elf übernommenen Befunden waren im V49-Dump drei als offen markiert. Zwei stornierte Bestellungen hatten jeweils eine als bezahlt erfasste Zahlung (`PAYMENT_PAID_ORDER_UNPAID`). Eine Versandmeldung war überfällig (`SHIPMENT_OVERDUE`). Joe hat bestätigt, dass alle drei Fälle im Produktivsystem bekannt, geprüft und in Ordnung sind. Sie stehen der Freigabe nicht entgegen. Die Bestätigung gilt nur für diese drei Fälle im unveränderten Stand.

### Dateiabgleich mit der V49-Kopie

**12.12.2026 · 1.669 von 1.672 referenzierten Dateien vorhanden.** Dieselbe V49-Datenbank erneut in ein isoliertes, leeres Ziel eingespielt und ohne Warnung importiert. Für die getrennt bereitgestellten Sicherungen ist kein gemeinsamer Schreibstopp bestätigt. Die alte App verwendet hier `public/images`, `private/images` und `production`. Mit den TypeScript-Standardpfaden würden unter anderem alle drei PDFs fehlen. Die [Kopieranleitung](deployment.md#ablauf) berücksichtigt beide Varianten.

| Zielordner | DB-Pfade | Dateien je Kopie | Fehlend | Zusätzlich |
|---|---:|---:|---:|---:|
| `public/article-subcategory-example-images` | 29 | 29 | 0 | 0 |
| `public/mug-variant-example-images` | 58 | 60 | 0 | 2 |
| `public/spod-listing-images` | 1.028 | 2.015 | 0 | 987 |
| `public/spod-mockups` | 384 | 756 | 0 | 372 |
| `public/spod-size-charts` | 63 | 124 | 0 | 61 |
| `public/prompt-example-images` | 94 | 93 | 3 | 2 |
| `private/print-images` | 13 | 13 | 0 | 0 |
| `private/production-artifacts` | 3 | 3 | 0 | 0 |
| **Summe** | **1.672** | **3.093** | **3** | **1.424** |

Alle 3.093 Dateien (223.079.941 Bytes) stimmten nach zwei lokalen Übertragungen je Pfad und SHA-256 mit der Quelle überein. Die 1.424 zusätzlichen Dateien in den acht Ordnern blieben erhalten. Außerhalb dieser Ordner lagen 3.097 Cache-Dateien und drei weitere öffentliche Bilder ohne Datenbankverweis. Sie blieben in der Sicherung. Keine Originale gelöscht.

**Drei fehlende Beispielbilder akzeptiert (12.12.2026).** Joe hat im Admin des Produktivshops geprüft, dass auch dort bei „Gladiator (Ancient Arena Hero)“ (100000), „Renaissance Fruit Portrait“ (100001) und „Pop Art“ (100043) keine Beispielbilder angezeigt werden. Er akzeptiert diesen Zustand für den Wechsel. Die drei Prompts sind archiviert, erscheinen daher nicht im [Katalog](../src/support/storefront.rs#L214) und haben keine Bestellpositionen. Alle 89 nicht archivierten Prompts haben ein Bild.

Die Ausnahme gilt nur für diese drei unveränderten Archivverweise. Bei einer Reaktivierung den jeweiligen Bildverweis prüfen. Die Probe ließ die Verweise unverändert.

**Druckbild im Entwicklungsprofil.** Beim ersten Abruf einer 400-Pixel-Vorschau eines 4.000 × 4.000 Pixel großen WebP erhielt der Client nach 31,284 s HTTP 503. Die Verkleinerung in `image` lief ohne Optimierung. Mit [Optimierungsstufe 3](../Cargo.toml#L50) für diese Bibliothek gelang die Einzelprobe bei leerem Cache in 10,239 s mit HTTP 200. Zeitlimit und Release-Profil blieben unverändert. Der [Bildtest](../tests/images.rs#L103) prüft nun auch die Admin-Vorschau und die unveränderte Originalauflösung.

**HTTP-Prüfung mit dem Release-Build.** Auf isolierten Datenbankkopien mit temporären Testzugängen und leerem Bild-Cache geprüft. Queue und Mail-Outbox blieben leer.

| Prüfung | Ergebnis |
|---|---|
| Öffentliche Bilder, 80 Pixel | 1.653 vollständige Antworten mit HTTP 200, drei erwartete HTTP 404 für die Archivbilder. Alle empfangenen Bilder stimmten mit `Content-Length` und dem neu erzeugten Cache überein. |
| Private Druckbilder, 400 Pixel | 13 von 13 im Admin abrufbar, langsamste Vorschau 2,321 s. Alle neun Bilder mit Konto waren für die Besitzer abrufbar. 26 anonyme und fremde Zugriffe sowie 13 öffentliche Bildabrufe ergaben HTTP 404. |
| Bestellhistorie | Bei allen sieben Positionen stimmten die Bildverweise im Kundenkonto und im Admin überein. Alle sieben Vorschauen mit 1.600 Pixeln ließen sich im Kundenkonto öffnen. |
| Produktions-PDFs | Alle drei SHA-256-Werte stimmten mit der Datenbank überein. Lieferant und Admin erhielten jeweils die Originaldatei. Das Kundenkonto erhielt dreimal HTTP 404. PDF.js las je zwei Seiten, davon eine mit Bild. |

Bei einer parallelen Prüfung im Entwicklungsprofil wechselte ein zweiter Test im selben Datenbankklon die Testpasswörter. Dabei schlug eine Statusprüfung für den PDF-Zugriff des Kunden fehl. Bei separater Wiederholung im Entwicklungsprofil und im Release-Build waren alle drei Zugriffe gesperrt. Die 12 Bildtests und 11 Importtests bestanden.

**Messung.** Das erste lokale Packen dauerte 16,818 s, das Entpacken 3,373 s, das Verteilen 0,512 s und der Abgleich 1,742 s. Beim Wiederholen mit der dokumentierten Ordnerauswahl und parallelen Builds dauerten Packen und Zählen 56,623 s, Entpacken samt Verteilung und `diff` 22,464 s und die SHA-256-Kontrolle 4,491 s. Das zweite Archiv umfasste 222.083.524 Bytes. Auch die Standardpfade mit je einer Testdatei pro Ordner bestanden die Gegenprobe. Die lokalen HTTP-Prüfungen im Release-Build dauerten für die öffentlichen Bilder 59,519 s, für die privaten Bilder und PDFs 33,283 s und für die Bestellhistorie 41,717 s. Die Prüfungen liefen teilweise parallel. Für das Wartungsfenster Sicherung, externe Übertragung, Prüfungen und Rückkehr in der Betriebsumgebung messen.

## Paket 6 · Freigabe und Wechsel

### Freigabeempfehlung

Den Wechsel verschieben, solange eine Zahlung verloren gehen kann, Aufträge doppelt ausgelöst werden können, fremde Daten sichtbar sind, ein benötigter Client ausfällt oder Importabweichungen ungeklärt sind. Für jede übrige Abweichung Entscheidung und Verantwortlichen festhalten.

- [ ] **Vor dem Wartungsfenster** den [Probelauf](deployment.md#probelauf) mit einer freigegebenen Produktivkopie und dem vorgesehenen Übertragungsweg wiederholen. Wartungsfenster und Abbruchzeit festlegen. Die Ergebnisse aus 1–5, Sicherungen, Wiederherstellbarkeit, gemeinsamen Speicher, Cookie-Konfiguration und Webhook-Ziele prüfen. Alte Mail-Queue leeren und laufende Produktionsaufträge erfassen.
- [ ] **Im Wartungsfenster** die [Umschaltanleitung](deployment.md#ablauf) mit dem letzten Datenstand ausführen. Schreibzugriffe der Quelle stoppen, Daten und Dateien übernehmen und abgleichen. Domain und Webhooks umstellen. Genau einen Scheduler sowie die benötigten Worker starten.
- [ ] **Direkt danach** mit frischem Browser und einem Browser mit altem Service Worker prüfen. Kundenlogin, Bestellhistorie, Bilder, Admin, Lieferantenportal, Queue und Scheduler kontrollieren. Eingegangene Zahlungen und Produktionsereignisse aus dem Wartungsfenster abgleichen.
- [ ] **Nach dem ersten vollständigen Durchlauf und am Folgetag** offene Zahlungen, Bestätigungen, Produktionsaufträge, Versandmeldungen, Mailfehler und Operations-Befunde kontrollieren. Abweichungen mit Zuständigkeit und Termin dokumentieren.

### Bei Abbruch

Solange das Ziel keine Änderungen angenommen oder extern ausgelöst hat, die geprobte Rückschaltung verwenden. Nach neuen Schreibzugriffen oder externen Aufträgen zuerst weitere Verarbeitung anhalten, beide Stände sichern und die betroffenen Vorgänge abgleichen. Eine blinde Rückschaltung kann Bestellungen verlieren oder Produktionsaufträge verdoppeln.

## Abnahmeprotokoll

Pro Durchlauf eine Zeile ergänzen. Keine Kundendaten, Tokens oder Zugangsdaten ins Repo übernehmen.

| Datum | Commits Quelle / Ziel | Paket oder Fall | Ergebnis und Beleg | Nächster Schritt und Zuständigkeit |
|---|---|---|---|---|
| 11.12.2026 | `e7347004` / `d7b090b9` | [Paket 1](#paket-1--bestellung-und-zahlung-absichern) | Alle 407 Rust-Tests bestanden, davon 12 Checkout-Tests mit PostgreSQL und simulierter Mollie-API. Formatprüfung, Clippy, TypeScript, Frontend-Lint und Build erfolgreich. | Entwicklung übernimmt Paket 2. Der Browservergleich folgt in Paket 4. |
| 11.12.2026 | `e7347004` / `c74020f4` | [Paket 2](#paket-2--eingaben-erhalten-und-fehler-verständlich-machen) | 414 Rust-Tests bestanden, davon sieben neue Fälle. Formatprüfung, Clippy, TypeScript, Frontend-Lint und Build erfolgreich. Browserprotokoll unter Paket 2. | Entwicklung und Betreiber klären die tatsächlich genutzten Schnittstellen in Paket 3. |
| 12.12.2026 | `e7347004` / `6705c8a0` | [Paket 3](#paket-3--kompatibilität-nach-tatsächlicher-nutzung) | 417 Rust-Tests und zwölf separate SPOD-MCP-Tests bestanden. Formatprüfung, Clippy, TypeScript, Frontend-Lint und Build erfolgreich. Betreiberentscheidung und Chromium-Prüfung mit zwei PDFs unter Paket 3. | Entwicklung und Abnahme vergleichen die Commit-Stände und starten Paket 4. |
| 12.12.2026 | `e7347004` / `46b1d85a` | [Paket 3, Nachtrag zu 3.2](#paket-3--kompatibilität-nach-tatsächlicher-nutzung) | 421 Rust-Tests bestanden, davon 14 [MCP-Tests](../tests/mcp.rs) mit Schema- und Schreibprüfungen. Formatprüfung, Clippy, TypeScript, Frontend-Lint und Build erfolgreich. | Entwicklung und Abnahme berücksichtigen den neuen Zielstand vor Paket 4. |
| 12.12.2026 | `e7347004` / `162928ff` | [Paket 3, Nachtrag zu 3.3](#paket-3--kompatibilität-nach-tatsächlicher-nutzung) | 423 Rust-Tests bestanden. Die [Weiterleitungstests](../tests/static_pages.rs#L168) prüfen 22 Pfadmuster, Abfrageparameter und die GET-Beschränkung. Formatprüfung, Clippy, TypeScript, Frontend-Lint und Build erfolgreich. | Entwicklung und Abnahme berücksichtigen die neuen Weiterleitungen beim Vergleich in Paket 4. |
| 12.12.2026 | `e7347004` / `5eadcff5` | [Paket 4, erster Lauf](#befunde-und-gegenproben) | B2 im Ziel blockiert. Mit den großen WebP-Druckbildern aus Chromium brach der Warenkorb-Upload im Entwicklungsprofil nach 30 Sekunden ab. | Entwicklung prüft die WebP-Verarbeitung und wiederholt den Einkauf. |
| 12.12.2026 | `e7347004` / `5eadcff5` mit angepasstem Entwicklungsprofil | [Paket 4, B1–B8](#paket-4--vergleich-im-browser) | Beide Shops in Chromium geprüft. Die [fünf Einkäufe](#einkäufe-in-chromium) stimmen im Gesamtbetrag überein. 11005 bestätigt die bekannte Nettoabweichung von einem Cent je Steuersatz. 425 Rust-Tests und alle weiteren CI-Prüfungen bestanden lokal. | Betreiber und Entwicklung übernehmen die Generalprobe in Paket 5. |
| 12.12.2026 | `e7347004` / `5703a1d5` mit erweitertem Importtest | [Paket 5, Lauf 1](#paket-5--generalprobe-mit-einer-datenkopie) | Synthetische V50-Kopie auf PostgreSQL 18. Alle 41 Tabellenzahlen, vier Dateien und acht Stichproben bestätigt. Rückkehr in 1,815 s bei schreibgeschütztem Ziel. | Entwicklung wiederholt den Import mit frischem Ziel. |
| 12.12.2026 | `e7347004` / `5703a1d5` mit erweitertem Importtest | [Paket 5, Lauf 2](#messzeiten-und-wartungsfenster) | Neuer Dump, leere Datenbank und leeres Volume. Identische Zählungen und Prüfergebnisse. 426 Rust-Tests, Formatprüfung und Clippy bestanden. | Joe prüft den Produktivbestand und legt mit der Entwicklung vor Paket 6 das Wartungsfenster fest. |
| 12.12.2026 | Go v1, Migration 40 / `5703a1d5` | [Paket 5, erster Dump](#nachtrag-zur-datenkopie) | Wiederherstellung erfolgreich. Vollimport wegen abweichendem Quellschema blockiert. Katalog separat über TypeScript `e7347004` erprobt. | Betreiber und Entwicklung klären Quelle und Übernahmeumfang vor der Freigabe. |
| 12.12.2026 | TypeScript V49 / `5703a1d5` | [Paket 5, Produktivdump Lauf 1](#nachtrag-zur-datenkopie) | 41 Tabellen, 4.656 Zeilen, beide Ziele umgeschlüsselt. Keine Importwarnung. | Entwicklung wiederholt den Import mit leerem Ziel. |
| 12.12.2026 | TypeScript V49 / `5703a1d5` | [Paket 5, Produktivdump Lauf 2](#nachtrag-zur-datenkopie) | Identische Zahlen, beide Läufe ohne Abweichung in 26 Datengruppen. HTTP-Prüfung auf separater Kopie bestanden. | Joe hat die drei Befunde geklärt. Die Dateiprüfung folgt im nächsten Lauf. |
| 12.12.2026 | TypeScript V49 / `5703a1d5` | [Paket 5, erste Dateikopie](#dateiabgleich-mit-der-v49-kopie) | 3.093 Dateien bytegleich. Drei referenzierte Beispielbilder archivierter Prompts fehlen in der Kopie. HTTP 503 bei großer Druckbildvorschau im Entwicklungsprofil. | Entwicklung optimiert die Verkleinerung und wiederholt den Test. |
| 12.12.2026 | TypeScript V49 / `5703a1d5` mit angepasstem Entwicklungsprofil | [Paket 5, zweiter Dateilauf](#dateiabgleich-mit-der-v49-kopie) | Kopieranleitung und 3.093 Prüfsummen bestätigt. Alle vorhandenen referenzierten Bilder und Produktions-PDFs abrufbar. 23 Bild- und Importtests bestanden. | Joe hat die drei fehlenden Archivbilder nach Prüfung im Produktivshop akzeptiert. Betreiber und Entwicklung messen Übertragung und Rückschaltung in der Betriebsumgebung. |
| 29.12.2026 | TypeScript V49 / `9d3c686` | [Paket 5, frischer Produktivdump auf laravel-rust 0.7.0](#nachtrag-zur-datenkopie) | Dump vom selben Tag auf PostgreSQL 18.7 ohne Netzzugang importiert, 1,5 s, keine Warnung. 41 Tabellen, 4.678 Zeilen. Spaltenvergleich ohne Abweichung bis auf die vorgesehenen Umwandlungen. Beide Produktionsziele umgeschlüsselt. Alle sieben Bestelllinks zeigen Status und Betrag. Dateien nicht geprüft. | Betreiber prüft die offene Versandmeldung zu 11005. Danach Probe in der Betriebsumgebung mit Dateien, Zeitmessung und Rückschaltung. |
