# Port-Restliste: Feature-Parity mit der TypeScript-Version

Stand 2026-12-04. Verglichen wurden die Quelle bei `d1133b0f` und dieses Repo bei `d85dc6d`. Zeilennummern gelten für diesen Stand und verschieben sich mit jeder Änderung.

Alle Befunde stammen aus Code-Lektüre, nichts wurde ausgeführt. Punkte mit **Erst nachweisen** sind begründete Vermutungen.

Die TypeScript-Version ist live und hat echte Bestellungen und Kunden. Die Portierung ist noch nicht live.

## So wird die Liste abgearbeitet

- **Quelle (Referenz):** `/home/joe/projects/voenix/voenix-shop-kotlin`, hier mit `Q:` abgekürzt. Trotz des Namens TypeScript: Backend in `Q:backend/src/modules/<modul>`, Frontend in `Q:frontend/src`. Die Begründungen stehen in `Q:docs/dev/backend/packages/*.md`. `Q:.worktrees/` ignorieren.
- **Ziel:** dieses Repo. Es gelten `AGENTS.md` und die Skills unter `.agents/skills/`. Framework-APIs nie raten, sondern über die Skill `writing-laravel-rust-apps` in der installierten Doku nachlesen.
- **Reihenfolge:** nach den Paketen im Abschnitt „Pakete". Die Nummern sind stabil und werden nicht neu vergeben.
- **Entscheidung nötig:** Punkt überspringen, bis Joe entschieden hat. Die Fragen stehen gesammelt am Ende.
- **Erst nachweisen:** zuerst einen Test schreiben, der das Problem zeigt. Schlägt er nicht fehl, den Punkt mit dem Vermerk „kein Handlungsbedarf" abhaken und den Test behalten.
- **Architektur:** Das Ziel ist Inertia. Fähigkeiten portieren, keine JSON-API nachbauen. Fehlercodes der Quelle werden zu Validierungsfehlern oder Flash-Meldungen.
- **Idiomatisch statt übersetzt:** Die Quelle gibt das Verhalten vor, nicht den Aufbau. Umgesetzt wird mit den Mitteln des Frameworks und im Stil des bestehenden Codes: ressourcenorientierte Handler, `Valid<T>`, Policies, Scheduler, Storage, Cache. Die TypeScript-Struktur aus Repositories, Services und Workern wird nicht nachgebaut. Ein „Vorschlag" in einem Punkt ist ein Ausgangspunkt; bietet das Framework etwas Passenderes, gilt das.
- **Migrationen:** nur vorwärts, also immer eine neue Datei unter `database/migrations/`.
- **Fertig heißt:** Akzeptanzkriterien erfüllt, ein Feature-Test in `tests/` deckt das Verhalten ab, und diese Befehle laufen grün: `cargo test`, `cargo clippy --all-targets`, `npm run types:check`, `npm run check`. Danach die Checkbox abhaken.
- Löst ein Punkt einen `shortcut:`-Kommentar auf, den Kommentar entfernen.

Größen: S = Stunden, M = etwa ein Tag, L = mehrere Tage.

## Pakete

Gearbeitet wird in den Paketen 1 bis 14 dieser Tabelle, nicht Punkt für Punkt. Ein Paket ist eine frische Agent-Sitzung. Die Abschnitte A bis G weiter unten ordnen die Punkte nur nach ihrer Art; sie sind keine Arbeitseinheiten.

- **Direkt auf `main`:** keine Branches und keine Pull Requests, solange der Shop nicht live ist.
- **Nacheinander:** ein Paket nach dem anderen. Fast alles berührt `src/routes/web.rs`.
- **Auftrag an die Sitzung:** „Arbeite Paket N aus `docs/porting-todo.md` ab." Die Punkte eines Pakets in der genannten Reihenfolge erledigen.
- **Abhaken:** Sind alle Punkte eines Pakets abgehakt, wird das Paket in der Tabelle von ⬜ auf ✅ gesetzt.
- **Review:** Die Pakete 1, 2, 3, 6, 8, 13 und 14 betreffen Geld, Sicherheit oder Kundendaten und bekommen vor dem Push ein Code-Review. Beim Rest reicht Joes Blick auf den Diff.

| Fertig | Paket | Inhalt | Punkte | Voraussetzung |
|:-:|---|---|---|---|
| ✅ | 1 | Sofort-Fixes | 1, 2, 3 | Punkt 1: Joe hängt das Volume um |
| ✅ | 2 | SPOD-Lagerbestand | 4 | — |
| ✅ | 3 | Bestellung und Zahlung | 16, 17, 18, 19 | — |
| ✅ | 4 | Daten und Constraints | 31, 32, 33, 34, 56 | eine gemeinsame Migration für 32 bis 34 |
| ✅ | 5 | SPOD-Sync | 25, 26, 27, 28, 29, 30 | — |
| ✅ | 6 | Accounts | 20, 22, 24 | — |
| ✅ | 7 | Statische Seiten | 5, 6, 13, 14 | 13 und 14 nach 5 |
| ✅ | 8 | Rechnung | 7 | — |
| ✅ | 9 | Admin-PDFs und Mail-Outbox | 9, 10 | — |
| ✅ | 10 | Plattform | 38, 39, 40, 41, 42, 43, 44 | — |
| ✅ | 11 | UI-Kleinkram | 45 bis 55 | — |
| ✅ | 12 | Bilder | 36, 35, 37, 8 | in dieser Reihenfolge; Punkt 8 baut auf dem Derivat-Cache aus 35 auf |
| ✅ | 13 | Access-Tokens und MCP | 12 | nach Paket 12, weil die verwaisten Bilder token-offen sind |
| ✅ | 14 | Datenübernahme | 58, 57 | zuletzt, wenn das Zielschema steht |

Keinem Paket zugeordnet, weil entfallen: 11, 15, 21, 23.

Ohne Paket erledigt: 59 (nachgetragen beim Review von Paket 6).

---

## A. Zuerst beheben (Geld oder Datenverlust)

- [x] **1 · Privaten Speicher auf das Volume legen (S)**
  - **Problem:** Die `local`-Disk ist `storage/app/private`. Dort liegen die Druckbilder (`print-images/`, `src/models/print_image.rs:22`) und die Produktions-PDFs (`production-artifacts/{job}/`, `src/models/production_job.rs:101-103`). Das Volume hängt in App, Worker und Scheduler nur an `/app/storage/app/public` (`docs/deployment.md:157,234,242`). Folge: Die Dateien sind nach jedem Deploy weg, und der Scheduler-Container sieht die Druckbilder des Web-Containers nicht.
  - **Soll:** Volume in allen drei Services an `/app/storage/app` mounten. `Dockerfile:25` um `storage/app/private` ergänzen. `docs/deployment.md` anpassen (Diagramm, Abschnitt `storage/`, Service-Tabellen, Checkliste, Fehlertabelle).
  - **Achtung:** Beim Umhängen müssen die vorhandenen Dateien im Volume in einen Unterordner `public/` umziehen. Das Umhängen auf Sliplane macht Joe; die Doku muss den Schritt beschreiben.
  - **Fertig wenn:** Dockerfile und Doku stimmen überein und die Doku den Umzug bestehender Dateien beschreibt.

- [x] **2 · Timeout für die Bildgenerierung anheben (S)**
  - **Problem:** `POST /generated-images` (`src/routes/web.rs:72`) wartet bis zu 2 × 120 s auf fal.ai (`src/support/fal.rs`, `TIMEOUT_SECONDS`). Das Framework bricht jede Anfrage nach 30 s mit 503 ab; der Coin ist dann abgebucht und der Erstattungszweig läuft nie.
  - **Quelle:** `Q:backend/src/main.ts:21-24` (255 s).
  - **Soll:** `Timeout::after(...)` von mindestens 250 s auf der Route. Dasselbe für `POST /admin/background-removals`. Die synchronen SPOD-Admin-Routen (`spod-webhook-subscription`, `spod-simulations`) prüfen und bei Bedarf ebenfalls anheben.
  - **Fertig wenn:** Die Routen tragen das Timeout. Ob der Sliplane-Proxy früher abbricht, ist unbekannt und gehört in `docs/deployment.md`.

- [x] **3 · Bestellbestätigung erst bei Zahlungseingang senden (S)**
  - **Problem:** Die Mail geht beim Aufgeben der Bestellung raus (`src/support/checkout.rs:239-241`). Wer bei Mollie abbricht, bekommt trotzdem eine Bestätigung.
  - **Quelle:** `Q:backend/src/modules/order/transitions.ts:37-63,102`, Begründung in `Q:docs/dev/backend/packages/order-package.md` („Why the confirmation mail waits for the payment").
  - **Soll:** Den Versand nach `Order::mark_paid` verlegen (`src/models/order.rs:120-147`). Das deckt Webhook, Abgleich, Admin-Nachprüfung und die kostenlose Bestellung ab. Kommentar in `src/mail.rs:61-62` anpassen.
  - **Fertig wenn:** Tests zeigen: keine Mail beim Aufgeben, genau eine beim Übergang zu PAID, auch bei einer kostenlosen Bestellung. `tests/checkouts.rs:160` ist angepasst.

- [x] **4 · SPOD-Lagerbestand portieren (L)**
  - **Problem:** Das Ziel kennt keinen Bestand. Ausverkaufte Varianten lassen sich bestellen und bezahlen.
  - **Quelle:** `Q:backend/migrations/V46__article_spod_variant_stock.sql`, `Q:backend/src/modules/production/spod/stock.ts`, `Q:backend/src/modules/article/spod-article/stock.ts`, `Q:backend/src/modules/spod/client.ts:165-172,441-460`, `Q:backend/src/modules/checkout/service.ts:181-183`, `Q:backend/src/modules/article/storefront.ts:120-137,254-255,282-283`, `Q:backend/src/modules/article/catalog.ts:140,171`.
  - **Regeln der Quelle:**
    - Spalte `spod_stock integer NULL` auf den Varianten. `NULL` heißt „nie gelesen"; `0` versteckt die Variante. **Abweichung (E11):** auch `NULL` versteckt. Die Spalte ist unabhängig von `active`.
    - Client: `GET /stock?limit&offset` antwortet `{items: {sku: menge}, count}`; `GET /stock/{sku}` antwortet eine Zahl.
    - Abgleich alle 15 Minuten je SPOD-Ziel, 100 SKUs pro Seite, höchstens 100 Seiten. Eine vollständige Liste setzt fehlende SKUs dieses Ziels auf `0`. Eine unvollständige Liste schreibt nur die genannten SKUs. Eine unbeantwortete Seite schreibt nichts.
    - Vor dem Aufgeben einer Bestellung: je SPOD-Zeile `GET /stock/{sku}`, insgesamt höchstens 5 s, nur Beantwortetes wird gespeichert. Eine ausverkaufte Zeile wird als `CART_ITEM_UNAVAILABLE` abgelehnt.
    - Der Filter „auf Lager" gilt für: Sichtbarkeit des Artikels (mindestens eine aktive Variante auf Lager), gelistete Varianten und Farben, Größentabelle, Navigation und die Kaufregel. Eine ausverkaufte Standardvariante gibt ihre Rolle an die erste lieferbare ab.
    - Der manuelle Katalog-Sync schreibt nie Bestand.
  - **Ziel:** neue Migration für `spod_variants`, `src/support/spod/client.rs`, neuer Task in `src/console/mod.rs`, `src/support/checkout.rs` (vor `place`), `src/support/catalog.rs` (Kaufregel), `src/support/storefront.rs` (Filter).
  - **Fertig wenn:** Tests decken ab: `NULL` und `0` verstecken; unvollständige Liste leert nichts; Checkout lehnt eine ausverkaufte Zeile ab; Standardvariante wandert.

---

## B. Fehlende Features

- [x] **5 · Statische Seiten (L)**
  - **Problem:** `/about`, `/faq`, `/terms`, `/shipping`, `/returns`, `/payment`, `/imprint` fehlen. Footer (`resources/js/components/shop/Footer.vue:82,99`), Checkout und Warenkorb verlinken sie bereits und laufen auf 404.
  - **Quelle:** `Q:frontend/src/views/shop/{About,Faq,Terms,Shipping,Returns,Payment,Imprint}View.vue`.
  - **Soll:** Routen und Inertia-Seiten. Die Texte `footerPages.*` liegen bereits in `resources/js/i18n/locales/`. Die Versandseite bekommt die Länder als Prop: Deutschland zuerst, der Rest nach lokalisiertem Namen sortiert, je Land Versandkosten und Freigrenze. Seitentitel in `PAGE_TITLE_KEYS` ergänzen (`resources/js/layouts/ShopLayout.vue`).
  - **Fertig wenn:** Jede Seite antwortet 200 und kein Link in Footer, Checkout oder Warenkorb führt mehr auf 404.

- [x] **6 · Datenschutzseite mit iubenda-Texten (M)**
  - **Quelle:** `Q:backend/src/modules/legal/index.ts:8-84`, `Q:frontend/src/lib/legalDocument.ts:9-24`, `Q:frontend/src/views/shop/PrivacyView.vue`.
  - **Regeln der Quelle:**
    - Der Server holt `https://www.iubenda.com/api/privacy-policy/48736531/no-markup` und `…/48736531/cookie-policy/no-markup`. Keine Weiterleitungen, 10 s Timeout, die Antwort muss `{success: true, content: <nicht leer>}` sein.
    - Cache 1 h. Danach wird die alte Kopie ausgeliefert, während im Hintergrund neu geladen wird. Scheitert das Nachladen, bleibt die alte Kopie. Nur ohne jede Kopie gibt es eine Fehlermeldung.
    - Das Frontend bereinigt mit DOMPurify: verbotene Tags `img`, `svg`, `figure`, `style`, verbotenes Attribut `style`. `.iub-manage-preferences-container` wird entfernt, `a.show_comp_link` zeigt auf `#cookie-policy-document`.
  - **Ziel:** Route `/privacy`, Framework-Cache, `dompurify` ist bereits Abhängigkeit.
  - **Fertig wenn:** Tests mit gefälschtem HTTP zeigen Erfolg, Auslieferung der alten Kopie bei Ausfall und die Fehlermeldung ohne Kopie.

- [x] **7 · Rechnungs-PDF für bezahlte Bestellungen (L)**
  - **Quelle:** `Q:backend/src/modules/order/invoice.ts` (Rendern `:84-209`, MwSt.-Aufteilung `:32-56`), `Q:backend/src/modules/order/routes.ts:58-70`, `Q:backend/src/modules/order/repository.ts:287-333,742-756`, `Q:docs/dev/backend/packages/order-package.md:669-700`, Button in `Q:frontend/src/components/shop/orders/OrderDetails.vue:776-788`.
  - **Regeln der Quelle:**
    - Nur der Besitzer der Bestellung und nur bei Status PAID. Alles andere ist dieselbe 404. Die Seite hinter dem Mail-Link bietet keine Rechnung.
    - Antwort: `application/pdf`, Dateiname `Rechnung-Voenix-Shop-<Bestellnummer>.pdf`, `Cache-Control: no-store`. Bei jedem Abruf neu gerendert, nirgends gespeichert.
    - Rechnungsnummer = Bestellnummer. Rechnungsdatum = Tag des letzten `ORDER_PAID`-Ereignisses in Europe/Berlin.
    - MwSt. je Satz aus `order_items.vat_percent`. Versand und Rabatt werden anteilig nach Warenwert auf die Sätze verteilt; der letzte Satz nimmt den Rest, damit die Summe dem gespeicherten Gesamtbetrag entspricht. Netto = kaufmännisch gerundet aus Brutto × 100 / (100 + Satz).
  - **Ziel:** neuer Handler als Unterressource der Bestellung, PDF mit `krilla` wie in `src/support/production/pdf.rs`, Button in `resources/js/components/shop/orders/OrderDetails.vue:184` (dort steht der `shortcut:`-Vermerk), i18n-Schlüssel `orders.downloadInvoice` existiert.
  - **Fertig wenn:** Tests decken ab: 404 für unbezahlt und fremd, PDF für den Besitzer, MwSt.-Aufteilung summiert bei gemischten Sätzen mit Rabatt und Versand exakt auf den Gesamtbetrag.

- [x] **8 · Verwaiste Bilder: Admin-Seite und Aufräumen (L)**
  - **Problem:** Nichts löscht je ein Druckbild; der private Speicher wächst unbegrenzt. Admins können private Bilder nicht ansehen.
  - **Quelle:** `Q:backend/src/modules/image/orphans.ts`, `Q:backend/src/modules/image/routes.ts:76-114`, `Q:backend/src/modules/article/image-references.ts:20-55`, `Q:backend/src/modules/cart/repository.ts:85-118`, `Q:frontend/src/views/admin/OrphanImagesView.vue`.
  - **Regeln der Quelle:**
    - Verwaist = Datei, die keine Referenz nennt und die mindestens 7 Tage alt ist.
    - Durchsucht werden der ganze öffentliche Speicher und im privaten nur `print-images/`. Nie gelistet: Symlinks, Pfade mit einem Segment, das mit `.` beginnt, andere Endungen als jpg, jpeg, png, webp.
    - Referenzen öffentlich: Beispielbilder von Subkategorien, Tassenvarianten und Prompts, SPOD-Bilder und SPOD-Größentabellen. Referenzen privat: `print_images`, die irgendeine Warenkorb- oder Bestellzeile nennt.
    - Löschen prüft jede Datei erneut. Bei privaten Bildern wird zuerst die `print_images`-Zeile gelöscht; scheitert das am Fremdschlüssel, bleibt die Datei. Danach verschwinden das Original und alle Verkleinerungen aus dem Derivat-Cache (Punkt 35). Antwort: gelöschte und behaltene Dateien.
    - Vorschau in der Liste über die Bildrouten aus Punkt 35 (Breite 400, Link auf 1600); private Bilder sind dort nur für Admins lesbar.
    - Seite: zwei Abschnitte (Kundenbilder, sonstige Bilder), je Anzahl und Gesamtgröße, „Alle löschen" je Abschnitt, Einzel-Löschen, Bestätigungsdialog, Hinweis auf behaltene Dateien.
  - **Ziel:** Ordner-Konstanten in `src/models/{article_subcategory,mug_variant,spod_article,prompt,print_image}.rs`, Navigation in `resources/js/components/admin/adminNavigation.ts`, `ConfirmDeleteDialog` und `AdminPageHeader` sind vorhanden.
  - **Fertig wenn:** Tests decken ab: junge Datei wird nicht gelistet, referenzierte nicht gelöscht, verwaiste gelöscht samt Zeile.

- [x] **9 · Admin-Produktions-PDFs pro Bestellung (S–M)**
  - **Problem:** Admins können nur das gespeicherte PDF eines bereits generierten SFTP-Jobs laden. Für Diagnose vor der Generierung und für SPOD-Zeilen gibt es nichts.
  - **Quelle:** `Q:backend/src/modules/order/routes.ts:90-156`, `Q:backend/src/modules/production/pdf/generator.ts:24-47`, `Q:frontend/src/components/admin/orders/AdminProductionPdf{Section,List,LookupForm}.vue`.
  - **Soll:** Frisch aus der aktuellen Bestellung rendern, ein Dokument je Lieferant. Datenprobleme (`MISSING_IMAGE`, `UNREADABLE_IMAGE`, `INVALID_SOURCE`) als Meldung statt Download. Abschnitt auf `resources/js/pages/Admin/Orders/Show.vue`, Suchformular nach Bestellnummer auf `Index.vue`.
  - **Ziel:** `pdf::render` in `src/support/production/pdf.rs:72` existiert und hat bisher nur einen Aufrufer.
  - **Fertig wenn:** Test lädt das PDF einer bezahlten Bestellung je Lieferant und sieht die Meldung bei fehlendem Bild.
  - **Umgesetzt:** Gerendert wird nur das angeforderte Dokument, nicht der ganze Satz; die Lieferantenliste auf der Bestellseite kommt ohne Rendern aus. Datenprobleme kommen als Toast zurück. Die Suche nach Bestellnummer filtert die Bestellliste (`?order=42`, auch `ORD-42`), statt die PDFs direkt auf `Index.vue` zu zeigen.

- [x] **10 · Mail-Outbox: Zustellung abgesichert, sichtbar und robust (M–L)**
  - **Problem:**
    - Das Framework reiht eine Mail erst nach dem Commit in die Queue ein. Scheitert das Einreihen, bleibt die Geschäftsänderung ohne Mail bestehen (Framework-Doku `queues.md`, „Database transactions").
    - Eine endgültig gescheiterte Mail liegt nur in `failed_jobs`. Die Bestell-Timeline zeigt keine Mails.
    - Wiederholt wird dreimal (10 s, 60 s); ein kurzer Sweego-Ausfall verliert Mails.
  - **Entschieden (E8):** absichern.
  - **Quelle:** `Q:backend/src/modules/email/outbox.ts:36-114`, `Q:backend/src/modules/email/worker.ts:11-33,87-123`, `Q:backend/src/modules/operations/repository.ts:19-24`, `Q:frontend/src/views/admin/OrderTimelineView.vue:163-196`, `Q:docs/dev/backend/packages/email-package.md`.
  - **Regeln der Quelle:**
    - Die Mail-Zeile wird in derselben Transaktion geschrieben wie die Geschäftsänderung (bezahlt, versendet, Alarm markiert). Ein Rollback verwirft sie.
    - Finding `EMAIL_STALLED`: ungesendet seit über 1 h oder nach 3 Versuchen. Finding `EMAIL_FAILED_PERMANENTLY`: 7 Tage sichtbar. Beide gehen in die Operations-Mail, außer die hängende Mail ist selbst eine Operations-Mail.
    - Timeline je Bestellung: Art, Empfänger, eingereiht, gesendet, Versuche, Fehlercode.
    - 10 Versuche mit wachsendem Abstand (1, 2, 4 … 60 min, etwa 4 h). Ein endgültiger 4xx-Fehler beendet sofort.
  - **Soll:**
    - Eine Outbox-Tabelle: Art, Empfänger, `order_id`, gerenderter Inhalt, eingereiht, gesendet, Versuche, nächster Versuch, endgültig gescheitert, Fehlercode.
    - Mails, die an eine Geschäftstransaktion gebunden sind, werden als Zeile in dieser Transaktion geschrieben statt per `mail::to(..).queue(..)`: Bestellbestätigung, Versandmail, Produzenten-Mail, SPOD-Alarm, Operations-Alarm, Magic-Coins-Mails. Account-Mails dürfen auf der Framework-Queue bleiben.
    - Ein Scheduler-Task sendet offene Zeilen nach dem Plan der Quelle. Findings und Timeline lesen aus der Tabelle.
    - Die Enum-Checks in `operations_findings` per Migration um die zwei Arten und den Subjekttyp `EMAIL` erweitern.
  - **Achtung:** Der gespeicherte Inhalt kann Links mit Token enthalten. Verschlüsselt ablegen oder nach dem Senden leeren.
  - **Ziel:** alle Aufrufe von `mail::to(` in `src`, `src/mail.rs`, `src/console/mod.rs`, `src/models/operations_finding.rs:15-28`, `src/support/operations.rs:17-25`, `src/support/orders.rs:150-158`, `resources/js/pages/Admin/Orders/Show.vue`.
  - **Fertig wenn:** Tests decken ab: Ein Rollback verwirft die Mail. Eine committete, ungesendete Mail geht beim nächsten Lauf raus. Eine gescheiterte Mail erzeugt ein Finding. Die Timeline listet die Mails der Bestellung. Wiederholungen folgen dem Plan der Quelle.
  - **Umgesetzt:** Tabelle `outbox_mails`, Inhalt als `Encrypted<MailContent>` und nach dem Senden geleert. Der Task `outbox` läuft jede Minute. Der Operations-Alarm wird jetzt zusammen mit `alerted_at` in einer Transaktion geschrieben. Eine hängende Operations-Mail wird gelistet, aber nicht gemailt. Tests prüfen Geschäftsmails über die Outbox-Zeilen (`app::testing::outbox`), nicht mehr über `mail::fake`.

- [x] **11 · PWA — entfällt**
  - Die Quelle entfernt die PWA (Entscheidung von Joe am 2026-12-04; der PR dazu war da noch offen, auf `main` steht der PWA-Code also eventuell noch). Nicht portieren.
  - Die ungenutzten Texte `pwaUpdate.*` und `pwaInstall.*` in `resources/js/i18n/locales/` können mit Punkt 43 entfernt werden.

- [x] **12 · Access-Tokens und MCP-Endpunkt (L)**
  - **Entschieden (E1):** portieren.
  - **Quelle:** `Q:backend/migrations/V38__create_access_tokens.sql`, `Q:backend/src/modules/account/routes.ts:412-442`, `Q:backend/src/modules/account/repository.ts:456-536`, `Q:backend/src/platform/auth/auth.ts:126-137,277-291`, `Q:backend/src/modules/mcp/`, `Q:frontend/src/views/admin/AccessTokensView.vue`, `Q:docs/dev/backend/packages/mcp-package.md`.
  - **Regeln der Quelle:**
    - Token `vnx_…`; gespeichert wird nur der SHA-256, der Klartext erscheint einmalig beim Anlegen. Kein Ablauf, Löschen widerruft. `last_used_at` höchstens einmal pro Minute.
    - Ein Bearer-Header entscheidet allein: ungültig 401, kein Admin 403, gültig ohne CSRF.
    - Token-offen: Tassen, Artikelkategorien und -subkategorien, SPOD-Artikel, Länder, Prompts, Preise, MwSt., Promotions, Lieferanten, verwaiste Bilder, Operations-Findings.
    - Nur mit Session: Bestellungen, Produktion, Produktionsziele, SPOD-Simulation, Lieferanten-Logins, Magic Coins, Hintergrundentfernung, private Bilder und die Token-Verwaltung selbst.
    - `/api/mcp`: zustandslos, verlangt ein Token (eine Session allein reicht nicht) und lehnt eine fremde `Origin` mit 403 ab. Drei Werkzeuge: `admin_endpoints(path?)`, `admin_read(path)`, `admin_write(method, path, body?)`. Antworten als `HTTP <status>` plus Body; eine Logzeile pro Aufruf ohne Token.
    - Admin-Seite: Namensfeld, einmalige Token-Karte mit Kopieren, fertiger `claude mcp add`-Befehl, Tabelle mit Name, Ersteller, angelegt, zuletzt benutzt, Widerrufen mit Bestätigung.
  - **Hindernis:** Das Ziel hat keine JSON-Admin-API, an die die Werkzeuge weiterreichen könnten.
  - **Vorschlag:**
    - Token-Prüfung als `RequestGuard` (Framework-Doku `authentication.md`, Abschnitt zu API-Tokens).
    - Die Werkzeuge reichen in-process an die bestehenden Admin-Routen weiter: Lesen über die Inertia-JSON-Antwort (`X-Inertia`-Header liefert Komponente und Props), Schreiben als JSON-Anfrage an dieselben Handler.
    - Vor der Umsetzung klären: wie das Framework Validierungsfehler und Redirects für solche Anfragen beantwortet, und wie Token-Anfragen von der CSRF-Prüfung ausgenommen werden.
    - Das Framework bringt kein MCP mit. Der Endpunkt spricht JSON-RPC mit `initialize`, `tools/list` und `tools/call`.
  - **Fertig wenn:** Tests decken ab: ungültiges Token 401; Nicht-Admin 403; ein Token kann keine Tokens anlegen oder widerrufen und erreicht keine Bestellrouten; fremde `Origin` 403; `admin_read` liefert die Länderliste; `admin_write` legt ein Land an.
  - **Umgesetzt:** Tabelle `access_tokens`, Guard `AccessTokens` (`src/http/guards.rs`). Die token-offenen Routen stehen in `web.rs` in einer eigenen `/admin`-Gruppe hinter `authenticate_admin`; alles andere bleibt hinter `Authenticate`. Eine Anfrage mit Bearer-Header verliert im `web`-Stack ihre Cookies und braucht deshalb kein CSRF-Token (`PreventRequestForgery` ist dafür durch `prevent_request_forgery` ersetzt). `/api/mcp` spricht JSON-RPC von Hand. Die Werkzeuge rufen die Admin-Routen in-process über den globalen Layer `ProvideAdminDispatch` auf, weil das Framework keinen eigenen Aufruf anbietet. Jede Unteranfrage bekommt einen frischen `AuthCache` aus `laravel-rust-http`; ohne ihn erreicht ein Token die Bestellrouten (ein Test prüft das). `admin_read` schickt einen Inertia-Besuch und gibt Komponente und eigene Props zurück; `admin_write` schickt JSON und gibt Redirect oder 422 zurück. Die Endpunktliste steht als Konstante in `src/support/mcp.rs`; ein Test hält sie deckungsgleich mit den Routen hinter `authenticate_admin`.
  - **Eingabeschemas für MCP.** Ohne Filter zeigt `admin_endpoints` eine Zeile pro Endpunkt. Mit einem Pfadpräfix wie `{"path":"/admin/countries"}` folgt unter jedem passenden Eintrag mit `json` das JSON-Schema für `admin_write.body`. `schemars` leitet die Schemas aus den Rust-Eingabetypen ab. Bei Änderungen an Validierungsregeln auch die Grenzen an den Feldern und die Abhängigkeiten für [Artikel](../src/support/mcp/articles.rs) und [Rabatte](../src/support/pricing.rs) prüfen. Die [MCP-Tests](../tests/mcp.rs) vergleichen Beispielanfragen mit der Antwort des Shops. Ob eine ID existiert oder ein Gutscheincode schon vergeben ist, prüft der Shop beim Schreiben.

- [x] **13 · Alte WordPress-Weiterleitungen (S)** — nach Punkt 5
  - **Quelle:** `Q:backend/src/platform/http/legacy-redirects.ts:12-44`.
  - **Soll:** 301 nur für GET und HEAD, Groß-/Kleinschreibung egal, Schrägstrich am Ende egal, Query bleibt erhalten, nie auf sich selbst. Zuordnung: `/impressum`→`/imprint`, `/widerruf`→`/returns`, `/versand`→`/shipping`, `/zahlung`→`/payment`, `/faq/`→`/faq`, `/ueber-uns`→`/about`, `/tassenuebersicht`→`/`, `/firmenkunden`→`/about`, `/pdf/agbs.pdf`→`/terms`.
  - **Fertig wenn:** Ein Test prüft jede Zuordnung samt Query.
  - **Umgesetzt:** als globale Middleware, weil der Router `/faq/` selbst als `/faq` beantwortet.

- [x] **14 · SEO-Dateien (S)** — nach Punkt 5
  - **Quelle:** `Q:frontend/public/{robots.txt,sitemap.xml,favicon.svg}`, `Q:frontend/index.html:5-20`.
  - **Soll:** Dateien nach `public/` übernehmen, Meta-Description, Open-Graph-Tags und Icon in `resources/views/app.html`.
  - **Fertig wenn:** `/robots.txt`, `/sitemap.xml` und `/favicon.svg` antworten 200 und die Sitemap nur existierende Seiten nennt.
  - **Umgesetzt:** Die Head-Tags kommen als Defaults aus `with_head` in `src/app.rs`, nicht aus `app.html`. Die PWA-Tags der Quelle entfallen mit Punkt 11.

- [x] **15 · Kampagnenseite `/royal-dog` — entfällt**
  - Entschieden (E2): nicht portieren. Das gilt auch für das Kampagnen-Ziel des Header-Logos (`Q:frontend/src/stores/shop/campaign.ts`).
  - Die ungenutzten Texte `royalDog.*` können mit Punkt 43 entfernt werden.

---

## C. Abweichendes Verhalten

### Bestellung und Zahlung

- [x] **16 · Coupon entfernen gibt die Reservierung frei (S)**
  - **Quelle:** `Q:backend/src/modules/cart/repository.ts:192-197`.
  - **Ziel:** `src/http/handlers/cart_promotions.rs:33-50`; `PromotionReservation::release` existiert.
  - **Fertig wenn:** Test: Eine Reservierung, die ein abgebrochener Checkout auf dem Warenkorb ließ, ist nach dem Entfernen des Codes frei.

- [x] **17 · Identische Warenkorbzeilen zusammenführen (S)**
  - **Quelle:** `Q:backend/src/modules/cart/repository.ts:361-407` (gleicher Artikel, Variante, beide Preise, Prompt und Bild; Obergrenze 99).
  - **Ziel:** `src/http/handlers/cart_items.rs:158-174`. Sichtbar nur beim Nachbestellen.
  - **Fertig wenn:** Test: Dieselbe Bestellzeile zweimal nachbestellt ergibt eine Zeile mit Menge 2.

- [x] **18 · Mollie-Zahlung nach gescheitertem Commit stornieren (S) — Erst nachweisen**
  - **Quelle:** `Q:backend/src/modules/order/payment/service.ts:377-380` (das Stornieren umschließt die ganze Transaktion).
  - **Ziel:** `src/support/payments.rs:66-75` storniert nur, wenn das Speichern scheitert.
  - **Erledigt:** Im Test nicht nachweisbar, weil jeder Test in einer nie committeten Transaktion läuft und `db::transaction` dort ein Savepoint ist. Der Storno umschließt trotzdem wie in der Quelle die ganze Transaktion (außer bei `AfterCommitError`, dann ist der Commit durch). Der Test `a_payment_the_shop_cannot_record_is_cancelled_at_mollie` deckt den Pfad über einen scheiternden Insert ab.

- [x] **19 · `no-store` auf Kundenseiten und Magic-Coins-Admin (S)**
  - **Quelle:** `Q:backend/src/modules/cart/routes.ts:91`, `Q:backend/src/modules/checkout/routes.ts:96,110`, `Q:backend/src/modules/order/routes.ts:15`, `Q:backend/src/modules/generator/routes.ts:24-27,190`.
  - **Ziel:** `/cart`, `/checkout`, `/orders`, `/order-confirmation`, `POST /magic-coin-request` und die Magic-Coins-Admin-Routen in `src/routes/web.rs`, mit `CacheHeaders::new().no_store()` wie in den bestehenden Gruppen. Vorher prüfen, ob das Framework für Inertia-Antworten schon einen Standard setzt.

### Accounts

- [x] **20 · Login wertet `?redirect=` aus (S)**
  - **Quelle:** `Q:frontend/src/views/auth/LoginView.vue:46-61`, `Q:frontend/src/components/shop/wizard/MagicCoinsExhaustedDialog.vue:45-50`.
  - **Ziel:** `src/http/handlers/session.rs:53-59`, Registrierung, `resources/js/components/shop/wizard/MagicCoinsExhaustedDialog.vue:159,165`.
  - **Soll:** Nur Pfade innerhalb des Shops annehmen, keine fremden Adressen.
  - **Fertig wenn:** Tests: Login mit `redirect=/wizard` landet dort; eine fremde Adresse wird ignoriert.

- [x] **21 · Lebensdauer von Reset- und Einladungslinks — entfällt**
  - Entschieden (E3): 60 min reichen. Die Quelle nutzt 24 h; die Mailtexte im Ziel nennen bereits 60 min.

- [x] **22 · Bestätigungslinks einmalig und ersetzbar machen (S–M)**
  - **Problem:** Die Links sind signierte URLs mit 24 h Gültigkeit. Ein älterer Link zur E-Mail-Änderung gilt weiter, nachdem ein neuer angefordert wurde. Die Änderung passiert beim bloßen Öffnen per GET, ein Link-Scanner kann sie auslösen.
  - **Quelle:** `Q:backend/src/modules/account/repository.ts:337-361,579-606` (ein Token je Nutzer und Zweck, ein neuer ersetzt den alten, Einlösen löscht ihn).
  - **Ziel:** `src/http/handlers/email_changes.rs:38-42,59-74`, `src/http/handlers/email_confirmations.rs:48`.
  - **Vorschlag:** Die gewünschte neue Adresse am Nutzer speichern und den Link dagegen prüfen; GET zeigt eine Bestätigungsseite, erst POST ändert.
  - **Fertig wenn:** Tests: Ein älterer Link wirkt nach einem neueren nicht mehr; ein eingelöster Link wirkt kein zweites Mal; GET ändert nichts.
  - **Umgesetzt:** Spalte `users.pending_email`; GET zeigt einen Bestätigen-Button, PUT auf dieselbe signierte URL ändert. „Ersetzbar" gilt nur für die E-Mail-Änderung. Die Kontobestätigung folgt seit Punkt 59 dem Laravel-Standard.

- [x] **23 · Client-IP für Rate-Limits — kein Handlungsbedarf**
  - Entschieden (E4): Der Sliplane-Proxy setzt nur die echte IP des Aufrufers; das hat ein früherer Test bestätigt. `trust_proxies(["*"])` in `src/app.rs:44` ist damit richtig.
  - Der Hinweis in `docs/deployment.md`, das sei ungeprüft, wird mit Punkt 44 korrigiert.

- [x] **24 · Session-Lebensdauer 24 h (S)**
  - **Quelle:** `Q:backend/src/platform/auth/cookies.ts:7`.
  - **Soll:** `SESSION_LIFETIME=1440` in `.env.example` und im Env-Block von `docs/deployment.md`.

- [x] **59 · Fremde Neuregistrierung einer unbestätigten Adresse (S–M)**
  - **Problem:** Wer eine noch unbestätigte Adresse erneut registriert, ersetzt deren Passwort (`src/http/handlers/registration.rs:31-38`). Ältere Bestätigungslinks bleiben gültig. Klickt der echte Inhaber danach irgendeinen Bestätigungslink, ist das Konto mit dem fremden Passwort aktiv, und der Fremde kann sich anmelden.
  - **Quelle:** `Q:backend/src/modules/account/repository.ts:104-131` ersetzt das Passwort ebenfalls, löscht dabei aber alle offenen Tokens. Ältere Links wirken dort also nicht mehr; der neue Link führt aber zum selben Ergebnis.
  - **Ziel:** `src/http/handlers/registration.rs`, `src/http/handlers/email_confirmations.rs`.
  - **Mindestens:** wie die Quelle, also eine Neuregistrierung macht ältere Bestätigungslinks ungültig. Besser: Das Bestätigen verlangt das Passwort des Kontos. Der echte Inhaber kennt das fremde Passwort nicht und aktiviert das Konto so nicht dafür.
  - **Fertig wenn:** Tests: Nach einer Neuregistrierung wirkt ein älterer Bestätigungslink nicht mehr; der gewählte Schutz gegen das fremde Passwort ist abgedeckt.
  - **Umgesetzt:** Laravel-Standard statt Quelle (E12). Eine vorhandene Adresse lässt sich nicht erneut registrieren, auch keine unbestätigte (`unique`). Nach der Registrierung ist man angemeldet und landet auf `/verify-email`; der Link (`EmailVerification`, 60 min, an die Adresse gebunden) wirkt nur in der Sitzung genau dieses Kontos. Der Inhaber holt sich eine fremd registrierte Adresse über „Passwort vergessen" zurück; das setzt sein Passwort und bestätigt die Adresse. Unbestätigte Konten können sich anmelden, aber nicht mit dem Konto einkaufen: `require_verified_customer` schickt sie auf Warenkorb-, Checkout-, Bestell- und Generierungsrouten zur Hinweisseite (Gäste bleiben durchgelassen), `RequireVerifiedEmail` sperrt Profil und Magic-Coin-Anfrage. `/email-confirmations` und `/confirm-email/{user}` entfallen.

### SPOD und Produktion

- [x] **25 · Katalog-Sync bleibt nach Worker-Abbruch nicht hängen (S)**
  - **Problem:** Der Zustand wird nur zurückgesetzt, wenn `run` zurückkehrt (`src/support/spod/sync.rs:207-241`). Nach einem Abbruch steht „läuft" 30 Tage im Cache, die Seite fragt alle 2 s nach und der Button bleibt gesperrt (`resources/js/pages/Admin/ProductionDestinations/Index.vue:37-41`).
  - **Soll:** `state()` wertet einen Lauf nur als aktiv, solange die Sperre gehalten wird oder der Fortschritt frisch ist.
  - **Fertig wenn:** Test: Ein Zustand mit Fortschritt, aber ohne Sperre, gilt als nicht laufend.
  - **Erledigt:** `state()` meldet Fortschritt ohne gehaltene Sperre als Bericht `STOPPED`. Die Sperre lebt 5 min und wird von einem Herzschlag jede Minute erneuert (siehe 29).

- [x] **26 · Rückmeldung bei gescheitertem Sync, Abbruch beim Herunterfahren (S–M)**
  - **Quelle:** Meldung „The sync stopped without a report; see the backend log." (`Q:frontend/src/stores/admin/productionDestinations.ts:464-468`); Abbruchsignal durch Client und Sync (`Q:backend/src/modules/spod/client.ts:227-244`, `Q:backend/src/modules/article/spod-article/sync.ts:221-223,668-680`).
  - **Ziel:** `src/support/spod/sync.rs:231-234` setzt bei Fehler auf leer zurück, das Panel verschwindet (`resources/js/components/admin/logistics/AdminSpodSyncPanel.vue:60`).
  - **Fertig wenn:** Ein gescheiterter Lauf zeigt die Meldung. Der Abbruch beim Herunterfahren ist nachrangig, sobald Punkt 25 erledigt ist.
  - **Erledigt:** Ein Fehler lässt den Fortschritt stehen, den `state()` als `STOPPED` mit der Meldung der Quelle zeigt. Kein eigenes Abbruchsignal: Ein beim Herunterfahren abgebrochener Lauf verliert seine Sperre und erscheint nach spätestens 5 min als gestoppt.

- [x] **27 · Sync blockiert die Mail-Queue nicht (S)**
  - **Problem:** Der Sync läuft bis zu 3 h auf der Standard-Queue mit einem Worker (`docs/deployment.md:235`).
  - **Soll:** Eigene Queue für `src/jobs/sync_spod_catalog.rs` mit eigenem Worker oder höhere Parallelität; `docs/deployment.md` anpassen.
  - **Erledigt:** Worker läuft mit `queue:work --concurrency=4` (`docs/deployment.md`). **Joe:** Override CMD des Worker-Services auf Sliplane anpassen.

- [x] **28 · SPOD-Alarm geht ohne Alarmadresse nicht verloren (S)**
  - **Problem:** Ohne `OPERATIONS_ALERT_EMAIL` schreibt `alert()` nur ins Log (`src/support/production/spod.rs:658-667`), der Aufrufer setzt trotzdem `blocked_alerted_at`. Die SPOD-Findings sind von der Operations-Mail ausgenommen (`src/models/operations_finding.rs:80-81`), also erfährt niemand davon.
  - **Quelle:** `Q:docs/dev/backend/packages/spod-fulfillment.md:379-401` (Start wird verweigert).
  - **Soll:** Ein SPOD-Ziel lässt sich ohne Alarmadresse nicht speichern, neben der bestehenden Prüfung `refuse_spod_without_webhook`. `blocked_alerted_at` nur setzen, wenn wirklich gesendet wurde.
  - **Fertig wenn:** Test: Speichern ohne Adresse wird abgelehnt.
  - **Erledigt:** `refuse_unattended_spod` prüft Webhook und Alarmadresse; `alert()` meldet, ob gesendet wurde.

- [x] **29 · Drei Randfälle im SPOD-Client (je S) — Erst nachweisen**
  - Die Sync-Sperre läuft nach 15 min ab und wird nur vor jedem Artikel erneuert (`src/support/spod/sync.rs:47,346`).
  - Die Anfrage-Taktung gilt pro Prozess, nicht pro Partnerkonto (`src/support/spod/client.rs:30,423-435`). Mit Punkt 4 fragen Web-, Worker- und Scheduler-Prozess gleichzeitig.
  - Die Kalibrierung liest nur PNG (`src/support/spod/calibration.rs:426-452`); die Quelle liest jedes Format.
  - **Erledigt:** Sperre: Ein Herzschlag neben dem Lauf erneuert sie jede Minute, unabhängig davon, worauf der Lauf wartet; ist sie abgelaufen, bricht der Lauf ab, statt neben einem neueren zu laufen. Der Herzschlag selbst läuft auf echter Zeit und hat keinen Test; getestet ist der Abbruch bei abgelaufener Sperre. Taktung: über den Rate-Limiter im gemeinsamen Cache, je Token (Test schlug vorher fehl). Kalibrierung: dekodiert über `image` (WebP-Test schlug vorher fehl).

- [x] **30 · Freigabe lehnt Steuerzeichen in der SPOD-Bestellnummer ab (S)**
  - **Quelle:** `releaseInput` in `Q:backend/src/modules/operations/schema.ts`.
  - **Ziel:** `src/http/handlers/admin/spod_job_releases.rs:22`.

### Daten

- [x] **31 · Löschen hinter `RESTRICT`-Fremdschlüsseln (S) — Erst nachweisen**
  - **Problem:** PostgreSQL 18 meldet einen blockierten `RESTRICT`-Delete als SQLSTATE `23001`. `db::is_foreign_key_violation` erkennt nur `23503`. Statt „wird noch verwendet" käme ein 500er.
  - **Quelle:** `Q:backend/src/platform/db/postgres-write.ts:1-4`.
  - **Ziel:** zwölf Aufrufstellen in `src`, betroffen unter anderem `src/http/handlers/admin/promotions.rs:125-129` und `suppliers.rs:83-88`.
  - **Soll:** Ein gemeinsamer Helfer, der beide Codes erkennt, an allen Stellen.
  - **Fertig wenn:** Test: Eine Promotion löschen, die eine Bestellung nennt, ergibt die Meldung statt 500.

- [x] **32 · Eindeutige Positionen (S) — Erst nachweisen**
  - **Quelle:** `UNIQUE(position) DEFERRABLE INITIALLY DEFERRED` auf Artikelkategorien, Tassen, SPOD-Artikeln, Prompt-Slots, Prompt-Kategorien und Prompts; `UNIQUE(category_id, position)` auf beiden Subkategorie-Tabellen (`Q:backend/migrations/V13…:83,105,167`, `V14…:49,88,108,140`, `V29…:98`).
  - **Achtung:** Die Constraints müssen aufgeschoben prüfbar sein, sonst scheitert das Umsortieren mitten in der Transaktion.

- [x] **33 · Fehlende Constraints (S)**
  - Eindeutiger Index auf `LOWER(email)` für `users` (`Q:backend/migrations/V11…:42-43`).
  - Check auf `order_items`: Breiten und Höhen > 0, Rand ≥ 0 (`V16…:143-153`, `V48…:45-53`).
  - Checks auf `spod_size_measurements`: `spod_size_id > 0`, `name <> ''` (`V36…:23-24`).

- [x] **34 · Zeitpunkt des letzten Operations-Scans in die Datenbank (S)**
  - **Quelle:** `Q:backend/src/modules/operations/repository.ts:94`, `V35`.
  - **Ziel:** `src/support/operations.rs:15,25` (Cache mit 30 Tagen, als `shortcut:` vermerkt).
  - **Soll:** In derselben Transaktion wie die Findings schreiben.

- [x] **56 · Länder per Migration anlegen (S)**
  - **Entschieden (E7):** Die Länder kommen aus einer Migration, nicht aus dem Seeder.
  - **Problem:** Eine migrierte, aber nicht geseedete Datenbank hat kein Versandland. Der Seeder legt außerdem `admin@example.com` mit Standardpasswort an und darf in Produktion nicht laufen.
  - **Soll:** Eine Migration legt die acht Länder mit den Werten aus `database/seeders/mod.rs:20-29` an (Versandkosten/Freigrenze in Cent: DE 599/5000; FR, IT, ES 799/10000; AT, BE, NL, SE 699/7500). Der Seeder legt keine Länder mehr an und liest Deutschland für die Lieferanten aus der Tabelle.
  - **Achtung:** Tests, die selbst Länder anlegen, treffen dann auf vorhandene Zeilen (eindeutiger Code).
  - **Fertig wenn:** Eine frisch migrierte Datenbank ohne Seeder hat acht Versandländer und die Tests sind grün.

---

## D. Bild-Pipeline

Entschieden (E5): wie die Quelle, alle drei Punkte. Die Kommentare im Ziel („there are no resized variants") sind damit überholt und werden entfernt. Begründungen der Quelle: `Q:docs/dev/backend/packages/image-package.md`.

- [x] **35 · Größenvarianten mit Cache (M–L)**
  - **Quelle:** `Q:backend/src/modules/image/codec.ts:44-75`, `Q:backend/src/modules/image/service.ts:60-106,171-196`, `Q:backend/src/modules/image/routes.ts:20-85`, `Q:frontend/src/lib/variantExampleImage.ts:14-29`.
  - **Regeln der Quelle:**
    - Feste Breiten 80, 200, 400, 1000, 1600; jede andere Angabe wird 400. Das Seitenverhältnis bleibt. Ausgabeformat nach Dateiendung (JPEG in Qualität 85 auf Weiß, PNG, WebP).
    - Verkleinerungen liegen unter `cache/<sichtbarkeit>/<breite>/<pfad>` und gelten, solange sie nicht älter sind als das Original. Gleichzeitige Anfragen teilen sich eine Berechnung. Fehlt das Original, ist die Antwort 404, auch wenn eine Verkleinerung im Cache liegt.
    - Drei Zugänge: öffentliche Bilder für alle, Druckbilder nur für ihren Besitzer, private Bilder nach Dateiname nur für Admins.
    - Verwendete Breiten: Produktkarten und Warenkorb 400, Neugestaltung aus einer Bestellung 1600.
  - **Ziel:** `/storage/...` und `/print-images/{id}` liefern immer das Original, bis 10 MiB je Thumbnail. Die Helfer ignorieren die Größe: `resources/js/lib/{promptExampleImage,mugVariantExampleImage,articleSubcategoryExampleImage,spodImages}.ts`, `src/http/handlers/print_images.rs:10-17`.
  - **Soll:** Eigene Bildrouten mit Breite, die Helfer und alle Bild-URLs im Frontend darauf umstellen. Der Cache darf einen Deploy überleben, muss es aber nicht.
  - **Fertig wenn:** Tests decken ab: Die angefragte Breite kommt in dieser Breite; eine unbekannte Breite wird 400; eine vorhandene Verkleinerung wird wiederverwendet und nach einem neueren Original neu berechnet; fehlendes Original 404; ein fremdes Druckbild 404.

- [x] **36 · Normalisierung beim Speichern (M)**
  - **Quelle:** `Q:backend/src/modules/image/codec.ts:11-14,84-108,114-170`, `Q:backend/src/modules/image/service.ts:123-133`, `Q:backend/src/modules/generator/upload.ts:65-67`, `Q:backend/src/modules/generator/fal.ts:160-164`.
  - **Regeln der Quelle:**
    - Jedes gespeicherte Bild wird aufrecht gedreht (EXIF) und als `<uuid>.webp` in Qualität 85 abgelegt.
    - Abgelehnt werden: leer, über 10 MiB, über 40.000.000 Pixel, nicht vollständig dekodierbar, anderes Format als JPEG, PNG oder WebP, angegebenes Format ungleich erkanntem.
    - Dieselbe Prüfung ohne Speichern gilt für Bilder, die an fal.ai gehen, für fal.ai-Ergebnisse und für die Hintergrundentfernung. Sie läuft, bevor ein Coin abgebucht wird.
  - **Ziel:** Bytes werden unverändert gespeichert: `src/support/example_images.rs:6-10`, `src/http/handlers/cart_items.rs:19,60`, `src/support/spod/sync.rs:790-816` (nimmt auch GIF an), `src/support/fal.rs:96-104,206-214`, `src/http/handlers/generated_images.rs:16`, `src/http/handlers/admin/background_removals.rs:12-27`. Die Produktion dekodiert ohne EXIF (`src/support/production/print_image.rs:38`); ein Hochkant-Foto würde gedreht gedruckt.
  - **Soll:** Eine gemeinsame Funktion für Prüfen und Speichern, an allen genannten Stellen verwendet.
  - **Vor der Umsetzung prüfen:** ob der `image`-Crate WebP verlustbehaftet und mit Transparenz kodieren kann; SPOD-Motive brauchen Transparenz.
  - **Geprüft:** `image` 0.25 kodiert WebP nur verlustfrei. Kodiert wird deshalb mit dem Crate `webp` (libwebp, statisch gebaut), verlustbehaftet in Qualität 85 mit voller Alpha-Qualität.
  - **Fertig wenn:** Tests decken ab: Ein JPEG mit EXIF-Drehung liegt aufrecht vor; eine abgeschnittene Datei, ein Bild über 40 Megapixel und ein falsch deklariertes Format werden abgelehnt; ein abgelehntes Bild kostet keinen Coin.

- [x] **37 · Cache-Header für ausgelieferte Bilder (S)**
  - **Quelle:** `Q:backend/src/modules/image/routes.ts:13-17,138-199`.
  - **Regeln der Quelle:** Öffentliche Bilder mit `Cache-Control: public, max-age=86400`, Druckbilder mit `private, max-age=3600`. Beide mit `ETag`, `Last-Modified`, 304 und Teilabrufen.
  - **Ziel:** `/storage` sendet nichts davon; `print_images::show` setzt `private, max-age=3600` ohne Validatoren. Mit den Routen aus Punkt 35 gehören die Header dorthin.
  - **Fertig wenn:** Ein Test bekommt mit passendem `If-None-Match` eine 304.

---

## E. Plattform und Betrieb

- [x] **38 · Security-Header (S–M)**
  - **Quelle:** `Q:backend/src/platform/http/app.ts:25-35,64-95`.
  - **Soll:**
    - `Referrer-Policy: strict-origin-when-cross-origin`, auf `/reset-password/{token}`, `/confirm-email/{user}` und `/confirm-change-email/{user}` stattdessen `no-referrer` (bisher nur `/order/{token}`).
    - `X-Frame-Options: DENY`.
    - CSP: `default-src 'self'; base-uri 'self'; object-src 'none'; frame-ancestors 'none'; form-action 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; connect-src 'self' data: blob:; worker-src 'self' blob:; manifest-src 'self'`. Das Inline-Skript für das Theme in `resources/views/app.html:6-15` braucht eine Nonce oder `'unsafe-inline'`.
    - HSTS `max-age=31536000; includeSubDomains` und `upgrade-insecure-requests` nur bei HTTPS. Die App setzt beides selbst, wie die Quelle.
  - **Fertig wenn:** Tests prüfen die Header auf einer normalen Seite und `no-referrer` auf den Token-Seiten.
  - **Erledigt:** globale Middleware `security_headers`, Token-Seiten über `no_referrer` an der Route. Das Theme-Skript läuft mit `'unsafe-inline'` wie in der Quelle. Im `local`-Environment fehlt die CSP, weil der Vite-Dev-Server die Skripte von einem anderen Origin liefert.

- [x] **39 · Konfiguration beim Start prüfen (M)**
  - **Quelle:** `Q:backend/src/platform/settings.ts:29-150,320-362`.
  - **Soll:** Start verweigern mit Nennung der Variable bei:
    - Mail-Versand aktiv ohne API-Schlüssel oder Absender,
    - fehlendem `GENERATOR_API_KEY` außerhalb des Dummy-Modus,
    - fehlendem `MOLLIE_API_KEY` oder Webhook-Secret unter 16 Zeichen,
    - SPOD-Webhook-Secret unter 32 Zeichen oder ohne `OPERATIONS_ALERT_EMAIL`,
    - `OPERATIONS_ALERT_EMAIL`, das keine kommagetrennte Liste gültiger Adressen ist,
    - öffentlicher Adresse ohne HTTPS außerhalb von localhost.
  - Dazu eine Zusammenfassung ohne Geheimnisse im Log (inklusive Mollie-Modus live/test) und Warnungen bei HTTPS-Betrieb mit `MAIL_MAILER=log` oder Generator-Dummy-Modus.
  - **Ziel:** `src/config/services.rs` (alles `Option`), `src/app.rs`. Den passenden Start-Hook in der Framework-Doku suchen.
  - **Erledigt:** `booted`-Hook, nur bei `APP_ENV=production`; lokal, in der CI und in Tests fehlen Mollie- und fal.ai-Schlüssel absichtlich. „Mail-Versand aktiv" heißt `MAIL_MAILER` ungleich `log`.

- [x] **40 · Bereitschaftsprüfung und Container-Härtung (S)**
  - **Quelle:** `Q:backend/src/platform/http/health.ts` (`/api/ready` mit `SELECT 1` in 2 s, sonst 503), `Q:Dockerfile:62,85,88-89` (`HEALTHCHECK`, Nicht-Root-User).
  - **Ziel:** `/up` prüft die Datenbank nicht; `Dockerfile` hat weder `HEALTHCHECK` noch `USER`.
  - **Achtung:** Ein Nicht-Root-User braucht Schreibrechte auf das Volume aus Punkt 1.
  - **Erledigt:** `GET /api/ready`, `USER app` (UID 10001), `HEALTHCHECK` mit dem Host aus `APP_URL`. **Joe:** vor dem Deploy `chown -R 10001:10001 /app/storage/app` in der laufenden App (`docs/deployment.md`, „Volume auf den Nicht-Root-Nutzer umstellen").

- [x] **41 · Kompression und Cache-Header für Build-Assets (S) — Erst nachweisen**
  - **Quelle:** gzip auf allen Antworten; gehashte `.js`, `.css`, `.woff2` mit `max-age=31536000, public, immutable` (`Q:backend/src/composition.ts:250-276`).
  - Zuerst an der laufenden Instanz prüfen, ob der Sliplane-Proxy bereits komprimiert (`Content-Encoding` in der Antwort).
  - **Erledigt:** Cache-Header über `cache_build_assets` (`ServeDir` des Frameworks setzt keine). Die Prüfung von `voenix.shop` zeigte `content-encoding: gzip`, aber das kommt aus der TS-App selbst (`hono/compress`), nicht vom Proxy. Deshalb komprimiert die App jetzt mit `CompressionLayer` von `tower-http` (gzip).

- [x] **42 · Zeitlimits für Datenbanksitzungen (S) — Erst nachweisen**
  - **Quelle:** `lock_timeout=10s`, `statement_timeout=30s`, Pool 20 (`Q:backend/src/platform/db/database.ts:38-50`).
  - **Erledigt:** nachgewiesen (beide `0`), jetzt über `initialize` in `src/config/database.rs`, Pool 20 (`DB_MAX_CONNECTIONS` überschreibt). Eine Datenübernahme mit längeren Statements (Paket 14) setzt ihr Limit selbst.

- [x] **43 · Skeleton-Reste entfernen (S)**
  - `example_middleware` (`src/app.rs:39`, `src/http/middleware/mod.rs`), `inspire` (`src/console/mod.rs:10`, `src/console/inspire.rs`), `ExampleEvent` und sein Listener, `example-channel` (`src/routes/channels.rs`).
  - `/api/version` (`src/routes/api.rs:7`), CORS für alle Origins (`src/config/cors.rs`), Fortschrittsbalken-Farbe `#F53003` (`resources/js/app.ts:8`).
  - `APP_NAME=Laravel` in `.env.example` (die Mail-Vorlagen drucken den Namen), `README.md` des Skeletons.
  - Ungenutzte Texte `pwaUpdate.*`, `pwaInstall.*` und `royalDog.*` in `resources/js/i18n/locales/` (Punkte 11 und 15 entfallen).
  - **Erledigt:** CORS antwortet auf keinem Pfad mehr. Der ungenutzte `Sentry`-Abschnitt in `src/config/services.rs` ist mit entfernt (zu 44).

- [x] **44 · `docs/deployment.md` aktualisieren (S)**
  - Der Scheduler-Abschnitt nennt nur den Zahlungsabgleich; er führt auch die ganze Produktion aus (`src/console/mod.rs:18-22`).
  - `PRODUCTION_SPOD_WEBHOOK_SECRET` und `PRODUCTION_SPOD_WEBHOOK_BASE_URL` fehlen im Env-Block.
  - `OPERATIONS_ALERT_EMAIL` ist nur für Magic-Coin-Mails beschrieben.
  - `SENTRY_DSN` ist dokumentiert, wird aber nirgends gelesen.
  - Der Abschnitt zu `X-Forwarded-For` nennt das Proxy-Verhalten ungeprüft; es ist bestätigt (Punkt 23).
  - Neu aufnehmen: `APP_KEY` verschlüsselt die SFTP-Passwörter und SPOD-Tokens der Produktionsziele. Den Schlüssel außerhalb von Sliplane sichern; beim Wechsel den alten in `APP_PREVIOUS_KEYS` eintragen.

---

## F. Kleinere UI-Lücken

- [x] **45 · Wizard beginnt immer auf dem Produktschritt (S)**
  - **Quelle:** `Q:frontend/src/views/shop/WizardView.vue:50-56` (`currentStep = shallowRef(1)`; Commit `461f311d`). Sonst erreicht ein Hoodie den Editor ohne gewählte Größe.
  - **Ziel:** `resources/js/pages/Shop/Wizard.vue:61` startet bei gewähltem Artikel auf Schritt 2.

- [x] **46 · Stilkarten zeigen den Prompt-Preis (S–M)**
  - **Quelle:** `Q:backend/src/modules/prompt/prompt/service.ts:45-54,192-198`, `Q:frontend/src/components/shop/wizard/steps/SelectStyleStep.vue:237-243` (mit durchgestrichenem Normalpreis bei Rabatt).
  - **Ziel:** `StorefrontPrompt` in `src/support/storefront.rs` ohne Preis, `resources/js/types/shop.ts`, `resources/js/components/shop/wizard/steps/SelectStyleStep.vue`. `catalog::prompt_price` existiert.

- [x] **47 · Magic-Coins-Admin: Shop-Aktivität und Kundenname (M)**
  - **Quelle:** `Q:backend/src/modules/generator/magic-coin-requests.ts:299-306,476-490`, `Q:frontend/src/views/admin/MagicCoinsView.vue:376,422,446-451`.
  - **Soll:** Je Anfrage Anzahl bezahlter Bestellungen, Anzahl aktiver Warenkorbpositionen und der Name aus der Lieferadresse; im Tab der gesperrten Nutzer bezahlte Bestellungen und Name.
  - **Ziel:** `src/http/handlers/admin/magic_coin_requests.rs:17-47` (dort der `shortcut:`-Vermerk), `resources/js/pages/Admin/MagicCoins/Index.vue`.

- [x] **48 · „Warenkorb leeren" (S)**
  - **Quelle:** `Q:frontend/src/views/shop/CartView.vue:70-78`, `Q:frontend/src/stores/shop/cart.ts:288-305`.
  - **Ziel:** `resources/js/pages/Shop/Cart.vue`; der i18n-Schlüssel existiert.

- [x] **49 · Listenfilter nach Speichern und Löschen behalten (S)**
  - **Quelle:** `Q:frontend/src/composables/useAdminArticleEditor.ts:147-151,265,308`, `Q:frontend/src/composables/useAdminPromptEdit.ts:447`.
  - **Ziel:** `redirect!(index)` ohne Query in `src/http/handlers/admin/mugs.rs:192,222,253`, `spod_articles.rs:208,256`, `prompts.rs:129,167`.

- [x] **50 · Lieferanten-Menüeintrag und Wurzelpfade (S)**
  - **Quelle:** `Q:frontend/src/components/shop/UserMenu.vue:46-51`, `Q:frontend/src/components/shop/MobileMenu.vue:260-269`; `/admin` leitet auf die Bestellungen, `/supplier` auf die Jobs.
  - **Ziel:** Die geteilte Prop `auth.user` trägt nur `email` und `is_admin` (`src/http/middleware/handle_inertia_requests.rs:29`); `/admin` und `/supplier` sind 404.

- [x] **51 · Lokalisierte Fehlerseite (S)**
  - **Quelle:** `Q:frontend/src/views/NotFoundView.vue` (große „404", Texte `notFound.*`, Zurück und Startseite).
  - **Ziel:** `resources/js/pages/Error.vue` ist das Skeleton.

- [x] **52 · Drei Formular-Details (je S)**
  - Löschen einer Slot-Variante vorab sperren, wenn Prompts sie nutzen, mit dem Hinweis „Remove this variant from prompts first." (`Q:frontend/src/views/admin/PromptSlotsView.vue:244-250`; `prompts_count` liegt bereits in den Props).
  - Das Coupon-Formular zeigt Fehler außerhalb der Validierung an (429, 5xx, Netzwerk; `Q:frontend/src/stores/shop/cart.ts:116-128,311-338`). **Erst nachweisen.** Bestätigt: Inertia ersetzte den Warenkorb durch die Fehlerseite (Test `guessing_codes_is_throttled_with_the_error_page`); das Formular fängt sie jetzt mit `onHttpException`/`onNetworkError` ab.
  - Seitentitel für Checkout, Bestellbestätigung, Bestell-Link und Bestellungen lokalisieren (`PAGE_TITLE_KEYS` in `resources/js/layouts/ShopLayout.vue:15-28`). **Erst nachweisen.** Bestätigt per Code: Die vier Seiten fehlten in `PAGE_TITLE_KEYS`, der Titel war nur „Voenix“. Kein Frontend-Test-Setup vorhanden.

- [x] **53 · Texte und Sortierung (je S)**
  - Die Meldung beim Löschen einer Subkategorie sagt „mugs", gemeint sind alle Artikel (`src/http/handlers/admin/article_subcategories.rs:87,142`).
  - Standardvarianten im SPOD-Editor nach Farbposition, Farb-ID, Varianten-ID sortieren (`src/http/handlers/admin/spod_articles.rs:129`).
  - Lieferanten-Logins nach Alter sortieren (`src/models/supplier.rs:31-32`).
  - Das Benutzermenü zeigt den Vornamen aus der Lieferadresse, sonst die E-Mail.
  - Logout landet auf `/` statt `/login`.

- [x] **54 · Kleine Abweichungen im Generator (je S)**
  - Die Mail „Coins gutgeschrieben" verlinkt `/products` (`src/http/handlers/admin/magic_coin_request_approvals.rs:64-68`).
  - Ein angemeldeter Kunde bekommt beim Generieren kein Gast-Cookie (`src/http/handlers/generated_images.rs:43,77`).

- [x] **55 · Entwicklungsdaten (S)**
  - Der Seeder legt keine Tassen, Prompts und Preise an; der Shop ist nach dem Seeden leer (`database/seeders/mod.rs`). Vorlage: `Q:scripts/seed-catalog.mjs`.
  - Optional: die Editor-Testfixture `/editor/test` und `/editor/test-spod` (`Q:frontend/src/lib/editorDevFixture.ts`). Nicht portiert.

---

## G. Datenübernahme

- [x] **58 · Alte Passwörter beim Login akzeptieren (S–M)**
  - **Entschieden (E10):** Übernommene Kunden melden sich mit ihrem bisherigen Passwort an; niemand muss es neu setzen.
  - **Quelle:** `Q:backend/src/modules/account/credentials.ts`. Format `v1$<iterationen>$<salt>$<hash>`: PBKDF2-HMAC-SHA256, Salt 16 Bytes, Hash 32 Bytes, beide Base64 ohne Auffüllzeichen. Die Zahl der Iterationen steht im Wert (produktiv 600.000). Ein fehlerhafter oder unbekannter Wert passt nie.
  - **Ziel:** `src/http/handlers/session.rs` prüft über `auth.validate` nur bcrypt.
  - **Soll:** Scheitert die normale Prüfung und beginnt der gespeicherte Wert mit `v1$`, das alte Format in konstanter Zeit prüfen. Bei Erfolg das Passwort sofort als bcrypt speichern und normal anmelden. Die Sperre nach Fehlversuchen gilt unverändert.
  - **Warum nur der Login:** Nach dem Umschalten sind alle abgemeldet. Jeder übernommene Kunde kommt also zuerst durch den Login oder durch „Passwort vergessen"; die Prüfungen des aktuellen Passworts im Profil sehen danach nur noch bcrypt.
  - **Fertig wenn:** Tests decken ab: Login mit einem alten Hash gelingt und stellt auf bcrypt um; ein falsches Passwort scheitert und zählt als Fehlversuch; ein verstümmelter `v1$`-Wert scheitert ohne Fehler.
  - **Umgesetzt:** in `src/http/handlers/session.rs` mit der Crate `pbkdf2`, die schon im Lockfile lag. Der Test-Hash ist mit Node erzeugt, wie in der Quelle. Ein Login mit altem Hash dauert die bcrypt-Zeit plus PBKDF2; an der Dauer ist also erkennbar, dass ein Konto noch einen alten Hash hat. **Grenze:** Ein altes Passwort über 72 Bytes scheitert schon an der Validierung von `Password` (bcrypt kann es nicht speichern); diese Kunden setzen es über „Passwort vergessen“ neu.

- [x] **57 · Bestandsdaten der TypeScript-Version übernehmen (L)**
  - **Entschieden (E6):** Die TypeScript-Version ist live; Bestellungen und registrierte Kunden müssen mit.
  - **Zeitpunkt:** zuletzt, wenn das Zielschema steht. Jede spätere Migration ändert sonst das Importziel.
  - **Soll:** Ein wiederholbarer Import aus der Quell-Datenbank (Schema `voenix`) in das Zielschema, in einer Transaktion, dazu die Kopie der Bilddateien und eine kurze Umschalt-Anleitung in `docs/deployment.md`. Vorlage für die Tabellengruppen: `Q:scripts/copy-database.sh`.
  - **Bekannte Unterschiede:**
    - **IDs:** Quell-IDs unverändert übernehmen und danach die Sequenzen setzen; Bestellnummern bleiben so erhalten. Artikel-IDs sind im Ziel nur je Typ eindeutig: `order_items` braucht `article_type`, `cart_items` die getrennten Spalten `mug_variant_id` und `spod_variant_id`.
    - **Tabellen:** `value_added_taxes` → `vats`, `magic_coins` → `magic_coin_balances`, `article_mugs` → `mugs`, `article_mug_variants` → `mug_variants`, `article_spod_*` → `spod_*`, `prompt_slot_variant_mappings` → `prompt_prompt_slot_variant`, die drei Tabellen der Produktionsziele → `production_destinations`, `production_jobs.request_id` → `order_id`, `countries.country_code` → `code`.
    - **Nutzer:** E-Mails klein schreiben. `email_confirmed` → `email_verified_at`. Die Adressspalten → `shipping_address` und `billing_address` (jsonb). `user_roles` → `is_admin`, `is_customer`, `supplier_id`. Den Passwort-Hash unverändert übernehmen; Punkt 58 prüft ihn beim Login.
    - **Zeiten:** `timestamptz` → `timestamp` ohne Zone, als UTC schreiben. `created_at` und `updated_at` setzen; im Ziel haben sie keinen Standardwert.
    - **Strengere Regeln im Ziel:** `print_image_id` ist in `cart_items` und `order_items` Pflicht (Quelle erlaubt `NULL`); Ländercode aus zwei Großbuchstaben; Promotions mit Prozent ≤ 100 und `starts_at <= ends_at`.
    - **Länder:** Punkt 56 legt sie per Migration an; der Import gleicht sie über den Code ab.
    - **Geheimnisse der Produktionsziele:** in der Quelle mit `PRODUCTION_SECRETS_KEY` verschlüsselt (`enc:v1:`, `Q:backend/src/platform/secret-box.ts`), im Ziel mit `APP_KEY`. Beim Import umschlüsseln oder die wenigen Passwörter und Tokens im Admin neu eintragen.
    - **Dateien:** Öffentliche Bilder liegen im Ziel in anderen Ordnern (Konstanten in `src/models/{article_subcategory,mug_variant,spod_article,prompt}.rs`), Druckbilder unter `print-images/` auf der privaten Disk.
    - **Nicht übernehmen:** `email_jobs`, `account_tokens`, `access_tokens` (Tokens neu ausstellen), `schema_migrations`, `operations_last_scan` und die Anker-Tabellen (`article_types`, `article_identities`, `article_variant_identities`, `article_category_ordering`, `prompt_ordering`).
    - **Gast-Cookies:** Der Cookie heißt im Ziel anders und ist anders verschlüsselt. Gast-Warenkörbe und Gast-Coins sind nach dem Umschalten nicht mehr zuzuordnen; Gast-Bestellungen bleiben über den Link aus der Mail erreichbar.
    - **Webhooks:** Die Pfade für Mollie (`/api/payments/webhook/{secret}`) und SPOD (`/api/production/webhooks/spod/{secret}`) sind gleich. Mit denselben Secrets und demselben Host bleiben offene Zahlungen und SPOD-Abos gültig.
    - **Sitzungen:** Alle Kunden sind nach dem Umschalten abgemeldet.
    - **Rechnungen (Punkt 7):** Das Rechnungsdatum ist das letzte `ORDER_PAID`-Ereignis; eine bezahlte Bestellung ohne dieses Ereignis bricht den Download mit 500 ab. `order_events` vollständig übernehmen und danach prüfen, dass jede `PAID`-Bestellung ein `ORDER_PAID` hat.
  - **Fertig wenn:** Ein Probelauf gegen eine Kopie der Produktivdatenbank läuft durch und lässt sich wiederholen. Die Zeilenzahlen je Tabelle stimmen. Eine übernommene Bestellung erscheint im Kundenkonto und im Admin samt Bildern. Ein übernommener Kunde meldet sich mit seinem bisherigen Passwort an (Punkt 58).
  - **Umgesetzt:** Befehl `legacy:import` (`src/console/legacy_import.rs`, Zuordnung in `legacy_import.sql`). Er liest das per `pg_dump` in die neue Datenbank gespielte Schema `voenix`, akzeptiert V48 bis V50, ergänzt fehlende Schritte in der Kopie und läuft in einer Transaktion: Daten, die eine strengere Regel des Ziels verletzen, werden vorab gesammelt gemeldet; danach Zeilenzahlen je Tabelle abgleichen und das Schema löschen. Die Sequenzen übernehmen den Stand der Quelle, damit auch Nummern gelöschter Bestellungen nicht neu vergeben werden; die Queue-Tabellen werden mit geleert. Die Geheimnisse der Produktionsziele schlüsselt er um (der Befehl fragt nach `PRODUCTION_SECRETS_KEY`). Eine neue Zieltabelle, die der Import nicht kennt, lässt ihn abbrechen. Tests in `tests/legacy_import.rs` mit dem Quellschema als Fixture. Umschalt-Anleitung und Ordnerzuordnung der Dateien in `docs/deployment.md`. Die [lokale Generalprobe](parity-fahrplan.md#paket-5--generalprobe-mit-einer-datenkopie) mit synthetischen V50-Daten auf PostgreSQL 18 bestand zweimal. Der [V49-Produktivdump](parity-fahrplan.md#nachtrag-zur-datenkopie) ließ sich ebenfalls zweimal fehlerfrei importieren. Die Historien wurden mit Testzugängen geprüft. Joe hat die [drei fehlenden Beispielbilder archivierter Prompts](parity-fahrplan.md#dateiabgleich-mit-der-v49-kopie) nach Prüfung im Admin des Produktivshops akzeptiert. Offen bleiben die Anmeldung mit einem bisherigen Kundenpasswort und die Probe in der Betriebsumgebung.
  - **Abweichungen:** Die Länder der Migration werden durch die der Quelle ersetzt (gleiche Codes, Quell-IDs), statt sie abzugleichen; so stimmen die `country_id` der Lieferanten ohne Umrechnung. Warenkorbposten ohne Druckbild und Betriebsbefunde zu Mails (`subject_type = 'EMAIL'`, sie zeigen auf `email_jobs`) bleiben zurück. Bezahlte Bestellungen ohne `ORDER_PAID` meldet der Befehl als Warnung, statt abzubrechen; die Quelle scheitert an ihnen ebenso.

---

## Entscheidungen

| Nr. | Frage | Stand |
|---|---|---|
| E1 | Access-Tokens und MCP-Endpunkt portieren? | **Ja.** Punkt 12, Paket 13. |
| E2 | `/royal-dog` portieren? | **Nein.** Punkt 15 entfällt. |
| E3 | Reichen 60 min für Reset- und Einladungslinks? | **Ja.** Punkt 21 entfällt. |
| E4 | Was tut der Sliplane-Proxy mit `X-Forwarded-For`? | **Er setzt nur die echte IP des Aufrufers** (früherer Test). Punkt 23 erledigt. HSTS setzt die App selbst (38); Die Kompression übernimmt die App (41), weil die TS-App sie selbst macht. |
| E5 | Bild-Pipeline: wie die Quelle (35, 36, 37), nur Normalisierung und Cache-Header (36, 37), oder beim Original bleiben? | **Wie die Quelle.** Punkte 35, 36, 37, Paket 12. |
| E6 | Werden Bestandsdaten übernommen? | **Ja.** Punkt 57, Paket 14. |
| E7 | Länder in eine Migration? | **Ja.** Punkt 56. |
| E8 | Mail-Versand an die Geschäftstransaktion binden? | **Ja, absichern.** Punkt 10 als Outbox. |
| E9 | Liegt der `APP_KEY` der Produktion an einem zweiten sicheren Ort? Ohne ihn sind die SFTP-Passwörter und SPOD-Tokens der Produktionsziele nicht mehr lesbar. | **Ja**, Joe legt ihn an einem zweiten sicheren Ort ab. Kein Code; die Doku-Zeile kommt mit Punkt 44. |
| E10 | Alte Passwörter (PBKDF2) beim Login weiter akzeptieren und auf bcrypt umstellen, oder setzen alle übernommenen Kunden ihr Passwort neu? | **Weiter akzeptieren.** Punkt 58. |
| E11 | Versteckt ein nie gelesener SPOD-Bestand (`NULL`) die Variante? Die Quelle zeigt sie. | **Ja, verstecken**, abweichend von der Quelle: Was nicht nachweislich vorrätig ist, wird weder gezeigt noch verkauft. Folge: neu synchronisierte Varianten erscheinen erst nach dem nächsten Bestandsabgleich (bis 5 min), Varianten ohne SKU nie. Der Abgleich läuft deshalb alle 5 statt 15 Minuten. |
| E12 | Kontobestätigung wie die Quelle oder nach Laravel-Standard? | **Laravel-Standard** (2026-12-11), abweichend von der Quelle: Anmeldung direkt nach der Registrierung, Bestätigungslink nur in der eigenen Sitzung. Punkt 59. |
