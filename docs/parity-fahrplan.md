# Fahrplan für Feature-Parity und Produktivwechsel

Ausgangsvergleich vom 11.12.2026 · TypeScript `e7347004` · Laravel Rust `0d490f89`

**Pakete 1 bis 3 sind abgeschlossen.** In Paket 4 vergleichen Entwicklung und Abnahme beide Shops im Browser.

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

- [x] **1.1 Fehler nach erfolgreicher Bestellung reproduziert.** Mit dem Handler aus `a8f0e5e6` lieferte der Checkout in beiden [neuen Tests](../tests/checkouts.rs#L434) HTTP 500. Der Datenbank-Hook lehnte nur das Speichern der Lieferadresse im Profil eines angemeldeten Kunden ab. In beiden Fällen gab es bereits eine Bestellung und einen geschlossenen Warenkorb. Im bezahlpflichtigen Fall hatte die simulierte Mollie-API die Zahlungs-URL schon geliefert.
- [x] **1.2 Fehlerbehandlung begrenzt.** Auf `d7b090b9` fängt der [Handler](../src/http/handlers/checkouts.rs#L58) nur Fehler beim Merken der Adressen ab. Er protokolliert [technische Fehlerdetails](../src/support/logging.rs) ohne Adressdaten. Die [nächste Shop-Ansicht](../resources/js/layouts/ShopLayout.vue#L72) zeigt den Hinweis einmal auf Deutsch oder Englisch. Beide Tests aus 1.1 erreichen die Bestätigung, einmal nach der Rückkehr von Mollie und einmal [direkt ohne Zahlung](../tests/checkouts.rs#L495).
- [x] **1.3 Gegenproben bestanden.** Auf `d7b090b9` verhindern [ungültige Adressen und fehlender Bestand](../tests/checkouts.rs#L296) weiterhin die Bestellung. Bei [abgelehnter Zahlung](../tests/checkouts.rs#L265) wird die Bestellung storniert und der Warenkorb bleibt aktiv. Die [Profiltests](../tests/checkouts.rs#L543) prüfen beide Haken, jeden einzeln und keinen. Bereits gespeicherte Adressen bleiben erhalten, wenn sie nicht ausgewählt wurden.

### Abnahme

**Bestanden auf `d7b090b9`.** `cargo test --test checkouts a_failed_profile_update` bestätigt in beiden Fällen genau eine Bestellung. Der bezahlpflichtige Fall liefert die bereits erzeugte Mollie-URL und erzeugt keine zweite Zahlung. Der kostenlose Fall führt ohne Mollie zur Bestätigung. Der Kunde muss in keinem der beiden Fälle erneut bestellen.

## Paket 2 · Eingaben erhalten und Fehler verständlich machen

- [x] **2.1 Wechsel zwischen Kasse und Warenkorb.** Auf `412f6097` verloren Gäste und Kunden ihre Eingaben. „Zurück“ zeigte nach einer Mengenänderung den alten Betrag. Auf `c74020f4` hält der [Checkout](../resources/js/stores/shop/checkout.ts) einen Entwurf pro Tab im Arbeitsspeicher, gebunden an Warenkorb und Konto. Die [Browsernavigation](../resources/js/stores/shop/navigation.ts) lädt Warenkorb und Kasse neu. Die im Warenkorb vereinbarten Stückpreise bleiben maßgeblich. Ein vollständiges Neuladen verwirft den Entwurf wie beim Store der Quelle.
- [x] **2.2 Versandländer.** Auf `412f6097` lieferte eine gescheiterte Länderabfrage HTTP 500. Eine leere Liste erschien als Ladefehler. Auf `c74020f4` erhalten Kasse und Profil bei einem Fehler `null`, bei fehlenden Zielen `[]`. Der [erneute Abruf](../resources/js/composables/useShippingCountries.ts) lädt nur `GET /api/countries`. Die [Checkout-Tests](../tests/checkouts.rs#L632) belegen, dass die Formulare erreichbar bleiben. Ohne Versandland entstehen weder Bestellung noch Zahlung. Nach Wiederherstellung erreicht genau eine Bestellung die simulierte Mollie-Seite.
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
| Alle Besucher, Katalogbilder | `/api/images/public/{breite}/{pfad}` | `/api/images/{breite}/{pfad}` liefert [das Bild in der gewählten Breite](../tests/images.rs#L165). |
| Besitzer und Admins, Druckbilder | `/api/images/guest/{breite}/{id}` bzw. `/api/images/private/{breite}/print-images/{datei}` | [Zugriffstest](../tests/images.rs#L258) für `/print-images/{breite}/{id}` und `/admin/print-images/{breite}/{datei}`. Alte Gast-Cookies verlieren ihre Zuordnung. |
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

Für beide Shops getrennte Testdatenbanken mit denselben Beispieldaten verwenden. Zahlungen, Mail und Produktion über Testzugänge oder Fakes abwickeln. Für jeden Fall die Schritte auf beiden Ständen ausführen und die letzte Spalte mit Ergebnis und Beleg ersetzen. Mindestens den vollständigen Einkauf auf Desktop und Mobilgerät sowie auf Deutsch und Englisch prüfen.

| Fall | Ablauf und erwartetes Ergebnis | Ergebnis |
|---|---|---|
| B1 Konto | Registrieren, Link in zweitem Browser öffnen, anmelden, bestätigen, Passwort zurücksetzen und E-Mail ändern. Abgelaufene Links erlauben einen neuen Versuch. | Offen |
| B2 Gestaltung | Tasse und Shirt auswählen, Foto laden, je ein Motiv mit beiden Bildmodellen erzeugen, im Editor anpassen und in den Warenkorb legen. Je erfolgreicher Generierung wird ein Coin abgezogen. | Offen |
| B3 Gast und Kunde | Rabatt anwenden, Land und Menge wechseln, Adressen bearbeiten, zurück zur Kasse. Beträge und Eingaben stimmen. SPOD erfordert eine Telefonnummer. | Offen |
| B4 Zahlung | Kostenlose Bestellung, erfolgreiche Zahlung, Abbruch und erneuter Zahlungsstart. Fehlenden und doppelten Webhook simulieren. Keine doppelte Einlösung, Bestätigung oder Produktion. | Offen |
| B5 Bestellung | Bestelllink ohne Login öffnen, Rechnung laden, nachbestellen und neu gestalten. Auch ein fehlendes Druckbild prüfen. | Offen |
| B6 Admin | Zahlung nachprüfen, manuell als bezahlt markieren und stornieren. Begründung und Akteur erscheinen in der Historie. Gestoppte Produktion startet keinen weiteren Auftrag. | Offen |
| B7 Lieferant | Eigenen Auftrag öffnen, PDF prüfen und Versand melden. Ein zweiter Lieferant sieht den Auftrag nicht. Versandmail und Status stimmen. | Offen |
| B8 Betrieb | SPOD-Sync und Bestandsabgleich prüfen, eine fehlgeschlagene Zustellung simulieren und Befund, Alarm sowie Wiederaufnahme kontrollieren. | Offen |

### Bereits entschiedene Unterschiede

Die [Entscheidungen der Portierung](porting-todo.md#entscheidungen) und die [belassenen Abweichungen](parity-todo.md#geprüft-und-belassen) bilden die Vergleichsgrundlage. Dazu gehören die entfallene PWA und Royal-Dog-Seite, die Anmeldung vor Kontobestätigung, kürzere Linklaufzeiten, abweichende Drosselung, die Gast-Bestellhistorie und ausgeblendete SPOD-Varianten ohne bekannten Bestand. Bei Rechnungen mit mehreren Steuersätzen, Versand und Rabatt die Cent-Verteilung separat vergleichen. Den Gesamtbetrag immer exakt abgleichen.

### Abnahme der Codeänderungen

Die betroffenen Feature-Tests ergänzen und die Prüfungen aus der [CI](../.github/workflows/ci.yml) mit einer Testdatenbank ausführen. Die Browserfälle zusätzlich protokollieren.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
npm run types:check
npm run check
npm run build
```

## Paket 5 · Generalprobe mit einer Datenkopie

- [ ] **5.1 Versionsstand klären.** Der [Importer](../src/console/legacy_import.rs#L13) akzeptiert V48 bis V50 und ergänzt fehlende Schritte. Die [Deployment-Anleitung](deployment.md#umstieg-von-der-typescript-version) nennt noch ausschließlich V48. Anleitung berichtigen und in [tests/legacy_import.rs](../tests/legacy_import.rs) V49 als Zwischenstand prüfen. Bereits vorhandene Statusnotizen und Produktionsstopps müssen erhalten bleiben.
- [ ] **5.2 Probelauf isolieren.** Neue, leere Zieldatenbank migrieren. Datenbank und Dateien aus einer zeitlich zusammengehörigen Kopie einspielen. Worker und Scheduler ausgeschaltet lassen und externe Live-Aufrufe unterbinden. `legacy:import` ersetzt die Zieldaten und entfernt nach Erfolg das eingespielte Quellschema. Vor dem Start die Zielverbindung kontrollieren.
- [ ] **5.3 Daten abgleichen.** Laufzeit, Tabellenzahlen, Importwarnungen und Dateizahlen je Ordner festhalten. Stichproben für Kundenlogin, Bestelllink, Rechnung, Druckbild, Produktions-PDF, offene Zahlung, stornierte Bestellung und Bildmodell prüfen. Bei Abweichungen Ursache klären und den Probelauf mit einer frischen Kopie wiederholen.
- [ ] **5.4 Verluste beziffern.** Gast-Warenkörbe und Gast-Coins sind über das alte Cookie nicht mehr zuordenbar. Positionen ohne Druckbild und alte Mail-Befunde bleiben zurück. Sitzungen, offene Kontolinks und MCP-Tokens werden ungültig. Neue Tokens und Hinweise für betroffene Nutzer vorbereiten. Bei übernommenen Passwörtern über 72 Bytes ist ein Reset erforderlich.
- [ ] **5.5 Rückkehr üben.** Vor dem ersten Schreibzugriff im Ziel die Rückschaltung von Domain und Diensten auf die unveränderte Quelle proben. Für den Fall späterer Probleme festlegen, wer Bestellungen, Zahlungen, Webhooks und bereits ausgelöste Produktionsaufträge zwischen beiden Datenständen abgleicht. Wartungsfenster aus gemessener Import-, Kopier- und Prüfzeit ableiten.

## Paket 6 · Freigabe und Wechsel

### Freigabeempfehlung

Den Wechsel verschieben, solange eine Zahlung verloren gehen kann, Aufträge doppelt ausgelöst werden können, fremde Daten sichtbar sind, ein benötigter Client ausfällt oder Importabweichungen ungeklärt sind. Für jede übrige Abweichung Entscheidung und Verantwortlichen festhalten.

- [ ] **Vor dem Wartungsfenster** die Ergebnisse aus 1–5, Sicherungen, Wiederherstellbarkeit, gemeinsamen Speicher, Cookie-Konfiguration und Webhook-Ziele prüfen. Alte Mail-Queue leeren und laufende Produktionsaufträge erfassen.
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
