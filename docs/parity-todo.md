# Parity-Restliste nach dem Nachaudit

Stand 2026-12-11. Verglichen wurden die Quelle bei `d1133b0f` (gleich `origin/main`) und dieses Repo bei `bcaffbc`.

Die Liste folgt auf `docs/porting-todo.md`, deren Punkte und Pakete alle erledigt sind. Die Nummern beginnen hier neu bei 1. Ein Verweis mit „alt" meint die alte Liste: „alt 57" ist deren Punkt 57, „alt E12" deren Entscheidung E12.

Es fehlt keine Seite und keine Geschäftsregel mehr. Offen sind Lücken für das Umschalten, Randfälle und Kleinigkeiten. Alle Befunde stammen aus Code-Lektüre; ausgeführt wurde nur `cargo test` (369 Tests grün). Im Browser wurde nichts geprüft.

## So wird die Liste abgearbeitet

Es gelten die Regeln aus `docs/porting-todo.md`, Abschnitt „So wird die Liste abgearbeitet": `Q:` ist `/home/joe/projects/voenix/voenix-shop-kotlin`, Framework-APIs werden nachgelesen statt geraten, Migrationen nur vorwärts, direkt auf `main`. Dazu:

- **Auftrag an die Sitzung:** „Arbeite Paket N aus `docs/parity-todo.md` ab." Ein Paket ist eine frische Sitzung, die Pakete laufen nacheinander.
- **Erst nachweisen:** zuerst einen Test schreiben oder im Browser zeigen, dass das Problem besteht. Besteht es nicht, den Punkt mit „kein Handlungsbedarf" abhaken.
- **Entscheidungen:** E1 bis E5 sind getroffen und stehen am Ende. Ein Punkt mit **Joe:** braucht vorher einen Handgriff von Joe.
- **Fertig heißt:** Kriterien erfüllt, ein Test deckt das Verhalten ab, und `cargo test`, `cargo clippy --all-targets`, `npm run types:check`, `npm run check` laufen grün. Danach Checkbox abhaken und das Paket in der Tabelle auf ✅ setzen.
- **Review:** Die Pakete 1, 3 und 4 betreffen Sicherheit, Kundendaten oder Geld und bekommen vor dem Push ein Code-Review.

Größen: S = Stunden, M = etwa ein Tag.

## Pakete

| Fertig | Paket | Inhalt | Punkte | Voraussetzung |
|:-:|---|---|---|---|
| ✅ | 1 | Vor dem Umschalten | 1, 2, 3, 4, 5 | — |
| ✅ | 2 | Betrieb | 6, 7, 8, 9, 10, 11 | — |
| ✅ | 3 | Konto und Zugriff | 12, 13, 14, 15 | — |
| ✅ | 4 | Bestellung, Mail, Produktion | 18, 19, 20, 21, 22 | 22: Joe zählt vorher (E5) |
| ✅ | 5 | Bilder, MCP, Eingaben | 23, 24, 25, 26 | — |
| ✅ | 6 | UI-Kleinkram | 27, 28, 29, 30 | — |
| ✅ | 7 | Nachzug der Quelle bis `e7347004` | 32, 33 | — |

Ohne Paket: 31 wartet auf den Merge von `feat/deploy-resilience` in der Quelle.

Paket 7 hat Vorrang vor dem Umschalten, soweit es den Import betrifft (32 und 33, je der Teil „Import").

Entfallen: 16 (E3) und 17 (E4).

Paket 1 muss vor dem Umschalten fertig sein. Die übrigen Pakete ändern Randfälle und können auch danach laufen.

---

## Paket 1 · Vor dem Umschalten

- [x] **1 · Alten Service Worker abräumen (S)**
  - **Problem:** Die Quelle registriert bei jedem Besucher einen Service Worker, der Seitenaufrufe aus seinem Cache mit dem alten `index.html` beantwortet (`Q:frontend/src/pwa.ts`, `Q:frontend/vite.config.ts:17-50`, `navigateFallback: '/index.html'`). Das Ziel liefert kein `/sw.js`. Wiederkehrende Besucher sehen nach dem Umschalten weiter den alten Shop, und dessen `/api/…`-Aufrufe laufen ins Leere. Dass ein 404 auf `/sw.js` den Worker nicht abmeldet, ist aus der Spezifikation hergeleitet und nicht im Browser geprüft.
  - **Soll:** `public/sw.js`, das sich abmeldet und alle Caches löscht. Vorlage: `frontend/public/sw.js` im Quell-Branch `origin/feat/deploy-resilience`. Die Datei darf nicht lange gecacht werden (`Cache-Control: no-cache`).
  - **Fertig wenn:** Ein Test bekommt `/sw.js` mit 200 und JavaScript-Typ. Die Checkliste in `docs/deployment.md` enthält den Schritt „mit einem Browser prüfen, der den alten Shop schon geladen hatte".
  - **Erledigt:** `public/sw.js` nach der Vorlage, aber mit `skipWaiting` und Neuladen der offenen Tabs: Anders als in der Quelle ist der alte Tab nach dem Umschalten ohnehin kaputt, weil seine API fehlt. Die Route `/sw.js` (`src/routes/web.rs`) liefert die Datei mit `Cache-Control: no-cache`; aus `public/` allein käme sie ohne. Umschalt-Schritt 8 in `docs/deployment.md`. Test in `tests/static_pages.rs`. Im Browser nicht geprüft.

- [x] **2 · Secrets und Tokens aus den Logs halten (S–M)**
  - **Problem:** Das Framework hängt den Pfad an jede Logzeile einer Anfrage (`request{… path=…}`, Framework-Doku `logging.md`, „Request context"). Bei `/api/payments/webhook/{secret}` und `/api/production/webhooks/spod/{secret}` steht damit das Secret im Log, sobald etwas loggt: `src/support/payments.rs:253`, `src/support/production/webhook.rs:112-136` und jede Fehlerzeile des Frameworks. Beim SPOD-Webhook ist das Secret die einzige Authentifizierung. Dasselbe gilt für `/order/{token}`, `/reset-password/{token}` und `/verify-email/{id}/{hash}`.
  - **Quelle:** loggt das Routenmuster, nie den Pfad (`Q:backend/src/platform/http/app.ts:97-109`).
  - **Soll:** Für diese Routen das Routenmuster statt des Pfads loggen. Den Weg dafür in der Framework-Doku suchen. Die URLs selbst müssen bleiben, weil Mollie und SPOD die bestehenden aufrufen (alt 57).
  - **Fertig wenn:** Eine Logzeile aus jedem der beiden Webhooks enthält das Secret nicht mehr. Als Test, wenn das Framework Logs im Test abgreifen lässt; sonst lokal nachgewiesen und im Punkt vermerkt.
  - **Erledigt:** Die Doku kennt keinen Weg; der Span entsteht im Kernel vor jeder Middleware. Die Middleware `log_route_instead_of_path` in den Gruppen `web` und `api` überschreibt `path` mit dem Routenmuster, für alle Routen wie in der Quelle. Das wirkt nur im JSON-Format; das Text-Format hängt den neuen Wert nur an. Deshalb verweigert die App in Produktion den Start ohne `LOG_FORMAT=json` (`src/config/services.rs`, Test in `tests/platform.rs`). **Joe:** `LOG_FORMAT=json` auf Sliplane setzen, in App, Worker und Scheduler.
  - **Lokal nachgewiesen** (Logs lassen sich im Test nicht abgreifen), SPOD-Webhook mit unbekanntem Ereignistyp: JSON `"path":"/api/production/webhooks/spod/{secret}"`; Text `path=/api/production/webhooks/spod/<secret> … path="/api/production/webhooks/spod/{secret}"`. Der Mollie-Webhook läuft durch dieselbe Middleware.
  - **Bleibt:** Die Zeile je Anfrage (`laravel::request`, in Produktion `debug`) nennt den echten Pfad; `docs/deployment.md` warnt davor, sie einzuschalten. Ebenso die Access-Logs des Sliplane-Proxys, wie bei der Quelle.

- [x] **3 · Zeitlimit für die Datenübernahme (S)**
  - **Problem:** Alt 42 vermerkt, die Datenübernahme setze ihr Limit selbst. Sie tut es nicht: `statement_timeout = 30s` aus `src/config/database.rs:14-15` gilt auch für `legacy:import` (`src/console/legacy_import.rs`, `legacy_import.sql`) und für `migrate --force`. Ein `INSERT … SELECT` über eine große Tabelle bricht dann ab.
  - **Soll:** Der Import hebt das Limit in seiner Transaktion auf (`SET LOCAL statement_timeout = 0`). `docs/deployment.md` nennt die 30 s für Migrationen.
  - **Fertig wenn:** Der Import setzt das Limit selbst, und der Vermerk in alt 42 stimmt wieder.
  - **Erledigt:** `SET LOCAL statement_timeout = 0` am Anfang von `src/console/legacy_import.sql`; es gilt für die ganze Transaktion, also auch für Prüfung und Zählung danach. `docs/deployment.md` nennt die 30 s für Migrationen. Ohne eigenen Test: Ein Statement über 30 s lässt sich im Test nicht sinnvoll erzeugen.

- [x] **4 · Import: zwei strengere Regeln vorab melden (S) — Erst nachweisen**
  - `promotion_redemptions.user_id` hat im Ziel einen Fremdschlüssel (`database/migrations/2026_12_03_170000_create_promotions_tables.rs:46`), in der Quelle keinen. Eine Einlösung, deren Nutzer gelöscht wurde, bricht den Import mit einem Datenbankfehler ab (`src/console/legacy_import.sql:344-346`).
  - Die `email`-Regel des Frameworks ist strenger als die der Quelle. Ein übernommenes Konto, dessen Adresse sie nicht besteht, scheitert im Login schon an der Validierung.
  - **Soll:** Beides in die Vorab-Prüfung von `legacy:import` aufnehmen. Ob danach etwas zu tun ist, zeigt der Probelauf gegen die Kopie der Produktivdaten (alt 57, macht Joe).
  - **Fertig wenn:** Tests in `tests/legacy_import.rs` mit je einer solchen Zeile: Der Befehl nennt sie, statt abzubrechen.
  - **Nachgewiesen:** Die Einlösung brach mit `violates foreign key constraint "promotion_redemptions_user_id_foreign"` ab; die Adresse `kundin@example..com` wurde ohne Meldung übernommen.
  - **Erledigt:** Einlösungen gelöschter Konten stehen in der SQL-Vorabprüfung. Die Adressen prüft `legacy:import` vorher in Rust mit der Regel des Logins (`required`, `email`, `max_length(255)`), weil SQL die Framework-Regel nicht nachbilden kann. Beide brechen mit einer Liste der IDs ab, bevor etwas geändert wird. Die Adressprüfung läuft vor der SQL-Prüfung; findet sie etwas, erscheinen die übrigen Fälle erst im nächsten Probelauf.

- [x] **5 · Scheduler-Sperren nach hartem Stopp (S) — Erst nachweisen**
  - **Problem:** Die vier Tasks halten ihre Überlappungssperre 30 min bis 2 h (`src/console/mod.rs:15,21,26,31`). Beendet ein Deploy den Scheduler mitten im Lauf, bleibt die Sperre vermutlich liegen. Produktion und Mail-Outbox stehen dann bis zum Ablauf. In der Quelle laufen die Worker im Prozess und starten mit ihm neu.
  - **Soll:** Nachweisen: Task starten, Prozess mit `SIGKILL` beenden, neu starten. Wenn bestätigt, `schedule:clear-cache` beim Start des Scheduler-Containers ausführen und in `docs/deployment.md` beschreiben.
  - **Achtung:** Der Befehl löst auch Sperren laufender Tasks (Framework-Doku `scheduling.md`). Das ist nur sicher, wenn Sliplane den alten Scheduler stoppt, bevor der neue startet.
  - **Fertig wenn:** Nach einem harten Stopp nimmt der Scheduler innerhalb von zwei Minuten wieder Arbeit auf.
  - **Nachgewiesen** (lokal, `CACHE_STORE=database`): `production` per Tabellensperre aufgehalten, `schedule:work` samt Kindprozess mit `SIGKILL` beendet. Die Zeile `…:overlap` in `cache_locks` blieb mit 1 h 59 min Restlaufzeit liegen; der nächste Scheduler übersprang `production` ohne Meldung. Nach `schedule:clear-cache` („Overlap lock cleared for `production`") lief es in der nächsten Minute wieder.
  - **Erledigt:** Der Scheduler startet mit `sh -c "./voenix-shop schedule:clear-cache && exec ./voenix-shop schedule:work"`, beschrieben in `docs/deployment.md`, Abschnitt Scheduler. Sicher, weil Sliplane mit Volume den alten Container stoppt, bevor der neue startet. **Joe:** Override CMD des Scheduler-Services auf Sliplane ändern. Ohne Test: Das Verhalten liegt in Framework und Startbefehl.

---

## Paket 2 · Betrieb

- [x] **6 · Fehlende Startprüfungen (S)**
  - **Quelle:** `Q:backend/src/platform/settings.ts`, `Q:backend/src/composition.ts`.
  - **Soll:** in der `booted`-Prüfung aus alt 39 (`src/app.rs:54`) ergänzen:
    - Ein aktives SPOD-Ziel ohne `PRODUCTION_SPOD_WEBHOOK_SECRET` verweigert den Start.
    - Fehlt der Speicherordner oder ist er nicht beschreibbar, verweigert die App den Start. Das fängt das vergessene `chown` aus alt 40 ab.
    - Warnung, wenn die Datenbankverbindung ohne TLS läuft.
  - Die Prüfsummen-Kontrolle der Migrationen entfällt; das Framework kennt sie nicht.
  - **Fertig wenn:** Tests wie bei alt 39.
  - **Erledigt** in `src/config/services.rs`, Tests in `tests/platform.rs`. Wie die Quelle zählt jedes SPOD-Ziel, nicht nur ein aktives: Die Artikel eines abgeschalteten Ziels können weiter verkauft werden. Fehlt die Tabelle noch (erstes `migrate`), gilt das als „kein Ziel", sonst könnte die Prüfung die Migration selbst blockieren. Der Speicher wird mit einer Probedatei auf jeder lokalen Disk geprüft (`local`, `public`, `image-cache`); ein fehlender Ordner wird dabei angelegt, wie in der Quelle. Die TLS-Warnung fragt `pg_stat_ssl` und erscheint wie die übrigen Warnungen nur bei `APP_URL` mit HTTPS; beim Postgres-Container im privaten Netz ist sie erwartet. Die Warnungen stehen jetzt in `startup_warnings`, damit ein Test sie sieht.

- [x] **7 · `/api/health` (S)**
  - **Quelle:** `Q:backend/src/platform/http/health.ts`. Das Ziel hat nur `/up` und `/api/ready`.
  - **Soll:** Route, die wie `/up` ohne Datenbank 200 antwortet. Ein Monitor, der den alten Pfad abfragt, schlägt sonst nach dem Umschalten Alarm.
  - **Fertig wenn:** Ein Test bekommt 200.
  - **Erledigt:** `src/http/handlers/health.rs`, Antwort wie die Quelle `{"status":"ok"}` mit `no-store`. Test in `tests/platform.rs`. Anders als `/up` gilt die Host-Prüfung von `APP_URL`, wie bei allen Routen der App.

- [x] **8 · Dateien beim Umschalten übertragen (S)**
  - **Problem:** Schritt 5 der Umschalt-Anleitung kopiert die Dateien aus dem alten Container (`docs/deployment.md:352`). Das alte Image bringt dafür `wormhole-rs` mit (`Q:Dockerfile:30-65`). Das neue Image hat nur `ca-certificates` und `curl` (`Dockerfile:18-19`) und kann nichts empfangen.
  - **Soll:** `wormhole-rs` wie in der Quelle ins Runtime-Image aufnehmen.
  - **Fertig wenn:** Die Anleitung nennt für Schritt 5 die genauen Befehle auf beiden Seiten.
  - **Erledigt:** Eigene Stufe `wormhole` im `Dockerfile`, gleiche Version und Prüfsumme wie die Quelle (0.8.1), dazu der Link `wormhole`. `docs/deployment.md`, Schritt 5: alte Seite packt und sendet, neue empfängt ins Volume, verteilt nach der Tabelle und vergleicht die Dateizahlen. Geprüft: Die Stufe baut, das Binary läuft auf `debian:trixie-slim`, die Verteil-Schleife lokal an einem nachgebauten Ordnerbaum. Eine echte Übertragung zwischen den Containern ist nicht geprüft.

- [x] **9 · 30-Sekunden-Limit auf langen Admin-Routen (S) — Erst nachweisen**
  - **Problem:** `slow()` (255 s, alt 2) tragen nur fünf Routen. Kandidaten ohne: `GET` und `DELETE /admin/orphan-images` (läuft über alle Dateien), `GET /admin/orders/{order}/production-pdfs/{supplier}` (erzeugt PDFs) und `POST /api/mcp` (reicht an diese Routen durch).
  - **Soll:** Mit realistischer Datenmenge messen. Wo es knapp wird, `slow()` ergänzen.
  - **Gemessen** (Release-Build, lokale SSD, Wegwerf-Test): `GET /admin/orphan-images` über 40 000 verwaiste Dateien 7–8 s; `DELETE` von 5 000 davon 14 s (prüft erst die ganze Liste neu, dann eine Abfrage je Druckbild); Produktions-PDF mit 5 Druckbildern zu 4000 × 4000 px, so groß wie der Editor sie liefert, 29 s. Wie viele Dateien die Produktion hat, ist nicht bekannt.
  - **Erledigt:** `slow()` auf allen vier Routen (`src/routes/web.rs`, `src/routes/api.rs`). Ohne Test: Die Zeitgrenze kommt vom Framework, und ein Test über 30 s wäre zu langsam. Nebenbei: Eine Löschliste über 2 MB, etwa 25 000 Einträge, lehnt die JSON-Grenze mit 413 ab.

- [x] **10 · Cookies und Datenschutztext (S)**
  - **Problem:** Das Ziel setzt andere Cookies als die Quelle: das Sitzungs-Cookie des Frameworks, `XSRF-TOKEN` für jeden Besucher und das Gast-Cookie `voenix_guest`. Die Cookie-Liste bei iubenda nennt noch die alten.
  - **Soll:** `docs/deployment.md` listet die Cookies des Ziels mit Zweck und Laufzeit. **Joe:** Liste bei iubenda anpassen. Die App hält die iubenda-Texte 30 Tage im Cache.
  - **Erledigt:** `docs/deployment.md`, Abschnitt „Cookies und Datenschutztext" unter dem Umstieg. Name, Laufzeit und Flags aus dem Framework-Code (`session_cookie`, `XSRF-TOKEN`) und `src/support/guest.rs`. Der Cache ist kürzer als gedacht: `cache::flexible` hält den Text eine Stunde frisch und nur bei Ausfall von iubenda bis zu 30 Tage. Punkt 15 ändert die Laufzeit von Sitzung und `XSRF-TOKEN`; dann die Tabelle anpassen. **Joe:** Liste bei iubenda anpassen.

- [x] **11 · Keine Fehlertexte im Log (S–M)**
  - **Entschieden (E1):** nur die Fehlertexte angleichen. Die Zeile je Anfrage und die Warnungen bei abgelehnten Anfragen bleiben weg.
  - **Quelle:** `Q:docs/dev/backend/conventions/logging.md`: Ein gefangener Fehler wird als `errorDetails(error)` geloggt, also mit Klasse, Code und Stack, nie mit seinem Text. Der Text kann Daten zitieren: die Eingabe eines Parse-Fehlers, die Antwort eines Anbieters samt Kundenadresse, die Werte einer Datenbankzeile.
  - **Ziel:** An 11 Stellen steht der Fehlertext im Log (`grep -rn '%error' src`), und das Framework loggt ihn bei jedem 5xx.
  - **Soll:** Die 11 Stellen loggen den Fehlertyp und, wo vorhanden, den Code statt des Texts. Für die 5xx-Zeile in der Framework-Doku suchen, ob sie sich anpassen lässt; wenn nicht, im Punkt vermerken.
  - **Fertig wenn:** `grep -rn '%error' src` findet nichts mehr, und die Fehlersuche bleibt möglich: Jede der Stellen nennt weiter, was scheiterte und an welchem Datensatz.
  - **Erledigt:** `error_details` in `src/support/logging.rs` gibt Typ, SQLSTATE (bei I/O-Fehlern die Art) und Ort des Fehlers zurück, nie den Text. Die 11 Stellen und die iubenda-Warnung in `src/http/handlers/privacy.rs` loggen damit; ihre IDs und Ordner bleiben. Ohne Test: Logs lassen sich im Test nicht abgreifen (Punkt 2). Belassen: die Render-Fehler von krilla in `src/support/production/pdf.rs` und `src/support/invoice.rs`, weil sie nur Schrift-, Bild- und Grenzfehler nennen; die Prüfung, die Text zitieren könnte, ist aus.
  - **5xx-Zeile:** lässt sich nicht anpassen. Das Framework loggt jede 5xx mit dem Text des Fehlers (Framework-Doku `logging.md`, „Errors and panics"); `with_errors` kann einen Typ nur ganz aus dem Log nehmen (`dont_report`), nicht seinen Text. Das wäre schlechter als der Text, deshalb bleibt sie. Bei einer Datenbankabfrage nennt der Text das SQL mit Platzhaltern; die Meldung von PostgreSQL selbst kann aber einen Wert zitieren (etwa `invalid input syntax`).

---

## Paket 3 · Konto und Zugriff

- [x] **12 · 429 in den Konto-Formularen (S) — Erst nachweisen**
  - **Problem:** Login, Registrierung, „Passwort vergessen", erneutes Senden der Bestätigung und die Magic-Coin-Anfrage sind gedrosselt (`src/routes/web.rs:86,90,94,111,128`). Nur das Coupon-Formular fängt die Antwort ab (alt 52). Die anderen zeigen vermutlich die englische Fehlerseite statt einer Meldung im Formular.
  - **Soll:** wie im Coupon-Formular mit `onHttpException` abfangen.
  - **Fertig wenn:** Im Browser nachgewiesen; es gibt kein Frontend-Test-Setup.
  - **Erledigt:** Bestätigt per Test `a_throttled_account_form_answers_with_the_error_page`: Login, Registrierung und „Passwort vergessen“ bekommen gedrosselt die Inertia-Fehlerseite mit 429. Die drei Formulare und das erneute Senden der Bestätigung fangen sie jetzt mit `onHttpException` ab (Login: `lockedOut` bei 429, sonst `generic`). Die Magic-Coin-Anfrage zeigte 429 schon an (`MagicCoinsExhaustedDialog.vue`). Ein Browser stand nicht bereit; **Joe:** einmal durchklicken.

- [x] **13 · Weiterleitungen nach Login und bei falscher Rolle (S)**
  - Ein Admin landet nach dem Login auf `/admin/countries` (`src/http/handlers/session.rs:83-93`). Quelle: `/`, nur reine Lieferanten auf ihre Jobs (`Q:frontend/src/router/authRedirect.ts:14-22`).
  - Eine falsche Rolle auf einer Admin- oder Lieferantenseite bekommt die 403-Seite. Quelle: Umleitung auf `/` (`Q:frontend/src/router/guards.ts`).
  - **Fertig wenn:** Tests für beide Fälle.
  - **Erledigt:** Nach dem Login geht nur ein Lieferant ohne Admin-Rolle auf seine Jobs, alle anderen auf `/`. `authenticate_admin`, `admin_session` und `supplier_pages` leiten einen GET-Seitenaufruf ohne Rolle auf `/` um; Formulare, JSON und Bearer-Anfragen bekommen weiter die 403 der Policy. Tests in `tests/session.rs`.

- [x] **14 · Reste der Kontobestätigung nach alt E12 (S)**
  - `GET /verify-email/{id}/{hash}` trägt kein `no_referrer` (`src/routes/web.rs:113-114`), anders als die übrigen Token-Seiten aus alt 38.
  - **Erst nachweisen:** Ein Gast legt einen Artikel in den Warenkorb, registriert sich und bestätigt. Liegt der Artikel danach im Warenkorb des Kontos? Zwischen Registrierung und Bestätigung sieht er ihn nicht, weil `require_verified_customer` ihn fernhält.
  - **Fertig wenn:** Tests für beides.
  - **Erledigt:** `no_referrer` ergänzt. Der Artikel bleibt im Gast-Warenkorb, das Konto startet leer; nach dem Abmelden ist er wieder da. Die Quelle verschiebt beim Login ebenso keinen Warenkorb (`Q:backend/src/modules/cart/repository.ts:14`), also kein Handlungsbedarf. Test `a_guest_cart_stays_with_the_guest_after_registering`.

- [x] **15 · Sitzung endet mit dem Browser (S)**
  - **Entschieden (E2):** wie die Quelle.
  - **Quelle:** Sitzungs-Cookie ohne `Max-Age`, die Sitzung gilt höchstens 24 h (`Q:backend/src/platform/auth/auth.ts:95-101`). **Ziel:** Das Cookie bleibt für `SESSION_LIFETIME` (1440 min) gültig, auch nach dem Schließen des Browsers.
  - **Soll:** `SESSION_EXPIRE_ON_CLOSE=true` in `.env.example` und im Env-Block von `docs/deployment.md`. **Joe:** die Variable auf Sliplane setzen.
  - **Fertig wenn:** Ein Test zeigt, dass das Sitzungs-Cookie nach dem Login kein Ablaufdatum trägt.
  - **Erledigt:** In `.env.example` und `docs/deployment.md` (auch in der Cookie-Tabelle). Test `a_login_lasts_until_the_browser_closes`. **Joe:** `SESSION_EXPIRE_ON_CLOSE=true` auf Sliplane setzen.

- [x] **16 · Rate-Limits und Login-Sperre — entfällt (E3)**
  - Die Zählweise des Frameworks bleibt. Die Einzelheiten stehen unter „Geprüft und belassen".

- [x] **17 · `/orders` nur für Angemeldete — entfällt (E4)**
  - Gäste sehen unter `/orders` weiter die Bestellungen ihres Gast-Cookies. Die Einzelheiten stehen unter „Geprüft und belassen".

---

## Paket 4 · Bestellung, Mail, Produktion

- [x] **18 · Sweego-Client angleichen (S)**
  - Der Client folgt Weiterleitungen (`src/support/sweego.rs`), und der `Api-Key` ginge mit. Mollie (`src/support/mollie.rs:21`) und fal.ai (`src/support/fal.rs:30`) schalten das mit `Policy::none()` ab. Quelle: `redirect: 'manual'` (`Q:backend/src/modules/email/delivery/sweego.ts:45`).
  - Mails gehen ohne Anzeigenamen des Empfängers und ohne `campaign-id` raus (`Q:…/sweego.ts:43`).
  - **Fertig wenn:** Ein Test prüft den gesendeten Request und dass eine 302-Antwort als Fehler zählt.
  - **Erledigt:** Eigener Client ohne Weiterleitungen und mit 30 s Timeout wie die Quelle. Die Outbox schickt `campaign-id` `voenix-email-{id}` als Transport-Option `SweegoCampaign` mit; Mails außerhalb der Outbox (Kontomails) gehen ohne, wie in der Quelle. Der Anzeigename steht verschlüsselt im Inhalt der Outbox-Zeile: Bestellbestätigung Vor- und Nachname der Lieferadresse, Versandmail deren Vorname, Produzentenmail `notification_name`, sonst die Bezeichnung des Ziels. Einen Namen mit Steuerzeichen lässt die Outbox weg, weil das Framework die Mail sonst ablehnt. Tests in `tests/outbox.rs`: `sweego_gets_the_customers_name_and_the_mails_campaign`, `a_redirect_from_sweego_is_a_failure`, `a_name_with_a_line_break_is_left_out`. Der Fake prüft nur, dass eine 302 als Fehler zählt; dass der Client ihr nicht folgt, sichert `Policy::none()` wie bei Mollie.

- [x] **19 · Alarm-Mails je Empfänger (S) — Erst nachweisen**
  - **Quelle:** eine Outbox-Zeile je Adresse aus `OPERATIONS_ALERT_EMAIL` (`Q:backend/src/modules/operations/worker.ts:63`, `Q:backend/src/modules/production/spod/repository.ts:89`).
  - **Ziel:** eine Zeile für alle (`src/support/operations.rs:59`, `src/support/spod.rs:657-677`). Lehnt Sweego eine Adresse ab, hängt die Mail vermutlich für alle.
  - **Fertig wenn:** Ein Test mit zwei Adressen findet zwei Outbox-Zeilen.
  - **Erledigt:** `OutboxMail::enqueue` schreibt eine Zeile je Adresse; das gilt für alle drei Alarmarten (Betrieb, SPOD, Magic-Coin-Anfrage), die Quelle macht es bei allen dreien so. Die Spalte heißt weiter `recipients`, hält aber nur noch eine Adresse. Test: `a_customer_out_of_coins_asks_for_more` in `tests/magic_coins.rs` mit zwei Adressen.

- [x] **20 · Fehler einer SFTP-Zustellung isolieren (S)**
  - **Problem:** `deliver(...).await?` reicht einen unerwarteten Fehler nach oben (`src/support/production/delivery.rs:26`), etwa ein Passwort, das sich nach einem `APP_KEY`-Wechsel nicht entschlüsseln lässt. Der ganze Produktionslauf bricht ab, jede Minute erneut, und alle späteren Zustellungen warten.
  - **Quelle:** fängt den Fehler und vermerkt `DELIVERY_FAILED` (`Q:backend/src/modules/production/delivery/deliverer.ts:218-225`).
  - **Fertig wenn:** Test: Eine Zustellung mit unlesbarem Geheimnis endet als `DELIVERY_FAILED`, die nächste wird trotzdem zugestellt.
  - **Erledigt:** Bestätigt: Der Lauf brach mit `decoding column secret` ab. Ein unerwarteter Fehler einer Zustellung wird jetzt mit `error_details` geloggt und als `DELIVERY_FAILED` vermerkt. Test `an_unreadable_secret_fails_its_delivery_and_spares_the_next` in `tests/production.rs`; die zweite Zustellung wird versucht (`CONNECTION_FAILED`), zustellen ginge nur mit einem echten SFTP-Server. **Nebenbefund:** Jedes Laden des Ziels scheitert an einem unlesbaren Geheimnis, also auch der Split einer neuen Bestellung dieses Lieferanten (bleibt je Anfrage isoliert und wird als Befund sichtbar) und die Admin-Liste der Ziele. Bei einem Schlüsselwechsel gehört der alte Schlüssel in `APP_PREVIOUS_KEYS`.

- [x] **21 · Mollie-Webhook mit unbekannter Zahlungs-ID (S) — Erst nachweisen**
  - **Ziel:** antwortet 200, ohne Mollie zu fragen (`src/support/payments.rs`). **Quelle:** fragt Mollie und antwortet 502, wenn Mollie nichts Brauchbares sagt, damit Mollie den Aufruf wiederholt (`Q:backend/src/modules/order/payment/routes.ts:7-25`).
  - **Soll:** Klären, ob eine unbekannte ID eine echte Zahlung sein kann, zum Beispiel ein Webhook vor dem Commit der Zahlungszeile. Wenn ja, wie die Quelle antworten.
  - **Erledigt, kein Handlungsbedarf:** Mollie ruft den Webhook nur bei einer Statusänderung, und die Zahlungszeile wird in derselben Transaktion geschrieben, die Mollie aufruft (`src/support/payments.rs`, `start`). Der Kunde bekommt den Checkout-Link erst nach dem Commit, eine Statusänderung davor gibt es also nicht. Scheitert der Commit, storniert das Ziel die Zahlung; deren Webhook ist zu Recht unbekannt. Auch die Quelle antwortet einer Zahlung, die Mollie kennt und sie nicht, mit 200 (`unknownPayment`); 502 gibt sie nur, wenn Mollie nichts Brauchbares sagt. Eine Wiederholung würde also auch dort nichts heilen. Abgedeckt von `tests/payments.rs` (`tr_unknown` → 200).

- [x] **22 · MwSt.-Aufteilung auf der Rechnung (S) — Erst nachweisen**
  - **Entschieden (E5):** erst zählen. Ohne betroffene Bestellungen bleibt das Ziel, wie es ist; mit betroffenen rechnet es wie die Quelle.
  - **Ziel:** `vat_breakdown` verteilt Versand minus Rabatt in einem Schritt auf die Sätze (`src/support/invoice.rs:40-88`), damit bei einer kostenlosen Bestellung mit zwei Sätzen keiner bei −1 Cent landet. **Quelle:** verteilt Versand und Rabatt getrennt (`Q:backend/src/modules/order/invoice.ts:32-56`). Bei gemischten Sätzen weicht das je Satz um bis zu 1 Cent ab; die Summe ist gleich.
  - **Risiko:** Rechnungen entstehen bei jedem Download neu. Eine übernommene Bestellung mit zwei Sätzen bekäme andere Beträge je Satz als das PDF, das der Kunde schon hat.
  - **Joe:** in der Produktivdatenbank der Quelle zählen:

    ```sql
    SELECT count(*) FROM (
      SELECT o.id
      FROM voenix.orders o
      JOIN voenix.order_items i ON i.order_id = o.id
      WHERE o.status = 'PAID' AND (o.shipping_cost_cents > 0 OR o.discount_cents > 0)
      GROUP BY o.id
      HAVING count(DISTINCT i.vat_percent) > 1
    ) betroffen;
    ```

  - **Soll:** Bei `0` den Punkt mit „kein Handlungsbedarf" abhaken. Sonst Versand und Rabatt getrennt verteilen wie die Quelle.
  - **Fertig wenn:** Im zweiten Fall zeigt ein Test für eine Bestellung mit zwei Sätzen, Versand und Rabatt dieselben Beträge je Satz wie die Quelle.
  - **Erledigt, kein Handlungsbedarf (E5):** Laut Joe (2026-12-11) gibt es in der Quelle keine Rechnung mit zwei MwSt.-Sätzen; das Ziel bleibt, wie es ist. Zwei Befunde fürs Protokoll: Die Rechnungen weichen nur ab, wenn Versand *und* Rabatt über 0 liegen; die Abfrage oben zählt mit `OR` zu viel. Und die Begründung im Kommentar von `vat_breakdown` trägt nicht: Bei einer kostenlosen Bestellung ist der Rabattanteil eines Satzes dessen Versandanteil plus sein ganzzahliger Warenwert, beide runden gleich, also landet auch die Quelle bei jedem Satz auf genau 0. Neue Bestellungen rechnen weiter nach dem Ziel; der Unterschied je Satz liegt bei höchstens 1 Cent.

---

## Paket 5 · Bilder, MCP, Eingaben

- [x] **23 · Bildrouten (S)**
  - Eine unbekannte Breite liefert das 400-px-Bild (`src/support/images/mod.rs:88-94`, `tests/images.rs:150`). Quelle: HTTP 400 (`Q:backend/src/modules/image/service.ts:83`).
  - **Erst nachweisen:** Ein Original über 10 MiB lässt das Derivat scheitern (`get_with_limit`, `src/support/images/mod.rs:175`). Nach dem Probelauf des Imports die Dateien über 10 MiB zählen.
  - **Erledigt:** Eine unbekannte Breite ist auf allen drei Bildrouten ein `400` (ohne Fehlertext; die Quelle schickt einen Feldfehler `size`). Das Derivat scheiterte nachweislich an einem Original über 10 MiB. Die Quelle begrenzt beim Verkleinern nur die Pixel (40 MP), nicht die Bytes; ein gespeichertes WebP kann größer sein als der 10-MiB-Upload, aus dem es entstand. Das Ziel liest Originale jetzt bis 64 MiB wie schon die Produktion (`print_image.rs`, `pdf.rs`); das Pixellimit bleibt. Zählen ist damit unnötig. Tests in `tests/images.rs`: `a_public_image_comes_in_the_requested_width`, `an_original_over_ten_mib_is_still_resized`. Wie bisher antwortet ein ungültiger Dateiname oder eine fremde Endung mit 404, die Quelle mit 400.

- [x] **24 · Weggelassene Wahrheitswerte in Admin-Eingaben (S)**
  - **Problem:** Betrifft nur Token- und MCP-Clients; die Formulare senden alle Felder. Die Quelle belegt fehlende Wahrheitswerte vor, das Ziel lehnt die Anfrage ab: `src/http/handlers/admin/article_categories.rs:18`, `mugs.rs:27,54,80-81,296`, `spod_articles.rs:25`.
  - **Soll:** `#[serde(default)]` mit den Vorgabewerten der Quelle.
  - **Fertig wenn:** Je Handler ein Test ohne das Feld.
  - **Erledigt:** Nachgewiesen: 422 „The active field is required". Vorgaben wie die Quelle: `active` bei Kategorien und Unterkategorien `true` (die Unterkategorie fehlte in der Liste), bei Tassen, Tassenvarianten und SPOD-Artikeln `false`, `is_default` der Variante `false`. `dishwasher_safe` belegt die Quelle nur innerhalb ihres Detail-Objekts vor; das Ziel setzt es deshalb auf `false`, sobald ein anderes Maß mitkommt, und meldet es sonst weiter als fehlend. Tests: `an_omitted_active_flag_makes_categories_active` (`tests/article_categories.rs`), `omitted_flags_take_the_defaults_of_the_source` (`tests/mugs.rs`), `an_omitted_active_flag_leaves_an_article_inactive` (`tests/spod_articles.rs`).

- [x] **25 · MCP-Protokollstände (S) — Erst nachweisen**
  - `PROTOCOL_VERSIONS` endet bei `2025-11-25` (`src/support/mcp.rs:14`); das SDK der Quelle bedient auch `2026-07-28`. Mit dem eingesetzten Client prüfen, ob er sich verbindet. Nur handeln, wenn er abbricht.
  - **Erledigt, kein Handlungsbedarf:** Geprüft am Client-SDK `@modelcontextprotocol/client` 2.4.0, das die Quelle einsetzt, nicht mit einem laufenden Client. Es verhandelt standardmäßig wie 2025 über `initialize` (`DEFAULT_VERSION_NEGOTIATION_MODE = "legacy"`). Im Modus `auto` fragt es zuerst `server/discover` und fällt bei jeder JSON-RPC-Fehlerantwort und jedem 4xx außer 401/403 auf `initialize` zurück; das Ziel antwortet `-32601`. Abbrechen würde nur ein Client, der fest auf `2026-07-28` steht (`pin`). Test `a_2026_client_falls_back_to_the_2025_handshake` in `tests/mcp.rs`.

- [x] **26 · Größenlimit für Uploads (S) — Erst nachweisen**
  - **Quelle:** nimmt 30 MB an und meldet größere Dateien als Feldfehler. **Ziel:** 16 MB Multipart-Limit des Frameworks; zwischen 16 und 30 MB kommt 413 statt eines Feldfehlers.
  - **Soll:** Limit auf den Upload-Routen anheben; den Weg in der Framework-Doku suchen.
  - **Erledigt:** Nachgewiesen. Die sechs Upload-Routen bekommen `LimitUploads::bytes(30_000_000)`, die Zahl der Quelle (`src/routes/web.rs`, `image_upload`). Test `an_upload_up_to_thirty_megabytes_is_a_field_error` in `tests/images.rs` (29 MB → Feldfehler, über 30 MB → 413). **Nebenbefund:** Als globale Middleware in `src/app.rs` ließ dieselbe Zeile `a_sync_creates_the_listed_articles_with_their_measured_print_frame` (`tests/spod_catalog_sync.rs`) jedes Mal mit Stack-Overflow abbrechen. Der Test liegt also knapp an der Stackgrenze des Debug-Builds; eine weitere globale Schicht kippt ihn.

---

## Paket 6 · UI-Kleinkram

- [x] **27 · Rechtsleiste lädt die Seite neu (S) — Erst nachweisen**
  - **Problem:** `resources/js/layouts/ShopLayout.vue:76` nutzt `<a :href>`. Wer aus dem Editor zu Impressum, Datenschutz oder AGB geht und zurückkommt, verliert den Entwurf. In der Quelle bleibt er im SPA erhalten.
  - **Soll:** `Link` statt `<a>`. Im Browser prüfen, ob der Entwurf danach überlebt.
  - **Erledigt:** Nachgewiesen aus dem Code, nicht im Browser: Die Entwürfe liegen nur im Speicher (`createGlobalState` in `resources/js/stores/shop/editor.ts`), ein `<a>` lädt die Seite neu. Die Rechtsleiste nutzt jetzt `Link`. Kein Test, das Frontend hat keinen Testlauf. Der Footer nutzt weiter `<a>`; auf seinen Seiten gibt es keinen Entwurf.

- [x] **28 · Lokalisierte Seitentitel (S) — Erst nachweisen**
  - **Problem:** `serverHead: true` (`resources/js/app.ts:6`) ersetzt möglicherweise den Titel aus `PAGE_TITLE_KEYS` (`resources/js/layouts/ShopLayout.vue:15-53`) durch den Titel des Servers. Dann wirkt der dritte Teil von alt 52 nicht.
  - **Soll:** Im Browser prüfen: Sprache Englisch, `/checkout`, Titel des Tabs.
  - **Erledigt:** Nachgewiesen aus dem Inertia-Quellcode, nicht im Browser: Bei jedem Seitenwechsel ruft der Head-Manager `updateServerHead` und ersetzt 1 ms später den `<title>` durch den des Servers, also nach dem `document.title` des Layouts. Das Layout setzt den Titel jetzt über `<Head :title>`; der Titel eines Providers steht in Inertias Liste nach dem des Servers und gewinnt. Kein Test, das Frontend hat keinen Testlauf. Ein kurzer Blick im Browser lohnt sich trotzdem: Sprache Englisch, `/checkout`, dann zu `/cart` und zurück.

- [x] **29 · Kleinigkeiten im Shop (je S)**
  - Profil: Der Haken „abweichende Rechnungsadresse" wird nicht gespeichert, sondern aus der vorhandenen Rechnungsadresse abgeleitet.
  - Die Produktübersicht räumt ungültige URL-Parameter nicht auf.
  - Ein roher `fetch` wiederholt bei 419 nicht mit frischem CSRF-Token; der Nutzer sieht einen allgemeinen Fehler.
  - Die Kontextleiste des Editors lädt das Variantenbild mit 400 statt 200 px.
  - Die Einladungsseite nutzt den Titel-Schlüssel `reset-password` statt `set-password` (`resources/js/pages/Auth/NewPassword.vue`).
  - Die Fehlerseite setzt keinen Titel und zeigt außer bei 404 die englische Meldung des Servers (`resources/js/pages/Error.vue`).
  - Ein Gast bekommt sein Cookie erst nach einer erfolgreichen Generierung. Scheitert die erste, bleibt eine verwaiste Guthaben-Zeile zurück.
  - **Erledigt:**
    - Rechnungsadresse: neue Spalte `users.has_separate_billing_address`, aus vorhandenen Adressen vorbelegt und beim Import übernommen. Das Profil speichert den Haken, eine gemerkte Rechnungsadresse im Checkout setzt ihn wie die Quelle. Tests `the_separate_billing_checkbox_stays_ticked_without_an_address` (`tests/profile.rs`), `a_customer_keeps_the_address_in_the_profile` (`tests/checkouts.rs`).
    - Produktübersicht: Ungültige `type`, `category` und `subcategory` verschwinden per `router.replace` aus der Adresse, andere Parameter bleiben.
    - 419: `fetchWithXsrf` (`resources/js/lib/xsrf.ts`) holt bei 419 per `HEAD /` ein frisches Token und sendet einmal neu; die 419-Antwort des Frameworks setzt selbst kein Cookie. Genutzt von Generierung, Freistellen und Magic-Coin-Anfrage. **Seit `laravel-rust` 0.7.0 entfallen:** Der Shop folgt dem Framework-Standard, `fetchWithXsrf` schickt nur noch das Token; abgelaufene Inertia-Formulare gehen mit einem Hinweis zurück (`src/app.rs`).
    - Kontextleiste: 200 px.
    - Einladung: Titel `set-password`, wenn die Seite `invited` ist.
    - Fehlerseite: Titel über `<Head>`; außer bei 404 eine eigene Überschrift „Etwas ist schiefgelaufen" statt der englischen Meldung.
    - Gast-Cookie: auch die 502 einer gescheiterten Generierung setzt es. Test `a_guest_keeps_the_cookie_of_a_failed_first_generation` (`tests/generated_images.rs`).
    - Ohne Test, weil ohne Frontend-Testlauf: Produktübersicht, 419, Kontextleiste, Einladung, Fehlerseite.

- [x] **30 · Kleinigkeiten im Admin (je S)**
  - Texte: „Article" → „Mug", „Synced" → „Sync", Schreibweise von „SPOD articles".
  - Der Lieferanten-Karte fehlt der Hinweis bei leerer Positionsliste.
  - In der SPOD-Simulation ist die Bestellnummer kein Link.
  - Der Dialog für Produktionsziele lehnt einen leeren Port und einen leeren Pfad ab; die Quelle belegt 22 und `/` vor.
  - Der Sync-Bericht zeigt die aktuelle Umgebung des Ziels statt der des Laufs.
  - Die Zeile eines Lieferanten ist nicht klickbar.
  - **Erledigt:** Die Pfeile lesen sich „Quelle → Ziel"; angeglichen wurde an die Quelle. Tassen-Editor: „New/Edit Article", „Delete article?", „An active article requires …", Löschtext wie die Quelle; „Back to Articles" auf beiden Editoren; „SPOD articles" in Navigation, Liste und Server-Titel, „Edit SPOD article"; Spalte „Synced". Die Lieferanten-Karte zeigt den Hinweis bei leerer Liste. Die Bestellnummer der SPOD-Simulation verlinkt auf die Bestellung. Der Dialog sendet bei leerem Port 22 und bei leerem Pfad `/`. Bericht und Fortschritt des Syncs speichern die Umgebung des Laufs, die Anzeige fällt bei älteren Berichten auf die aktuelle zurück (Test in `tests/spod_catalog_sync.rs`). Die Lieferantenzeile öffnet den Dialog per Klick, Enter und Leertaste; die Knöpfe darin öffnen nur ihren eigenen.

---

## Paket 7 · Nachzug der Quelle bis `e7347004`

Die Quelle steht jetzt bei `e7347004` (`origin/main`, 2026-12-11). Seit `d1133b0f` kamen genau die beiden Branches aus Punkt 31 dazu. Die Begründungen stehen in `Q:docs/dev/backend/packages/order-package.md` („The manual status change"), `production-package.md` („Cancelling the production of an order"), `operations-package.md`, `prompt-package.md` („The image model") und `generator-package.md`.

- [x] **32 · Bestellstatus von Hand ändern (M)** — Quelle: `d1133b0f..232fab35`, Migration `Q:backend/migrations/V49__manual_order_status.sql`
  - **Verhalten:** Ein Admin setzt eine Bestellung von `PENDING` auf `PAID` oder von `PENDING`/`PAID` auf `CANCELLED`, jeweils mit Pflichtbegründung (getrimmt, 1 bis 1000 Zeichen). Jeder andere Wechsel ist ein Konflikt (Quelle: 409).
    - `PENDING → PAID` läuft wie eine Zahlung: Einlösung der Promotion, `PAID`, Produktionsanfrage, Bestätigungsmail.
    - `PENDING → CANCELLED`: Reservierung frei, die Bestellung zählt nicht mehr als offener Warenkorb.
    - `PAID → CANCELLED`: Die Produktion stoppt, Einlösung und Geld bleiben. Erstattet wird im Mollie-Dashboard, der Webhook verbucht `PAYMENT_REFUNDED` wie bisher.
    - Das Ereignis (`ORDER_PAID`/`ORDER_CANCELLED`) trägt Akteur `ADMIN`, die User-ID, Ursache `MANUAL` und die Begründung in der neuen Spalte `order_events.note`.
    - Eine laufende Mollie-Zahlung wird nach dem Commit storniert. Die Antwort meldet, ob das klappte (`paymentCancelled`: ja, nein, keine Zahlung); die Seite warnt bei „nein". Ein spätes `PAID` nach manuellem `PAID` erzeugt eine Warnung im Log.
  - **Produktion:** Neue Spalte `production_requests.cancelled_at`. Jede Stufe, die Arbeit holt oder meldet, filtert darauf: Aufteilung, Generierung, SFTP-Lieferung, SPOD-Übermittlung, offene Jobliste von Lieferant und Admin, Befunde, Badge der unversandten Bestellungen. Jede Stufe prüft `cancelled_at` zusätzlich beim Start je Zeile; die SPOD-Übermittlung prüft auch direkt vor `createOrder` und vor `confirmOrder`. Versandliste, Einzeljob, SPOD-Freigabe und Versand-Eintrag funktionieren weiter.
  - **Befunde:** `PAYMENT_PAID_ORDER_UNPAID` schließt bei manueller Stornierung schon bei einer Teilerstattung (`refunded_amount_cents > 0`), sonst erst bei voller. `SPOD_QUARANTINED` und `SPOD_REMOTE_ATTENTION` mit `NEEDS_ACTION` bleiben auch bei gestoppter Anfrage offen, `SPOD_REMOTE_ATTENTION` mit `CANCELLED` nur bei aktiver. Die übrigen Produktionsbefunde entfallen bei gestoppter Anfrage.
  - **Admin-Seite:** Auf der Bestellseite „Mark as paid" und „Cancel order" mit Dialog für die Begründung (`Q:frontend/src/components/admin/orders/OrderStatusChangeDialog.vue`). Die Begründung steht in der Historie, und die Zeitleiste zeigt die Anfrage als gestoppt (`OrderTimelineView.vue`, `OrderTimelineProduction.vue`, `ReleaseSpodJobDialog.vue`).
  - **Ziel:** Als Sub-Ressource, etwa `POST /admin/orders/{order}/status` mit `Valid<T>`; Fehlercodes werden Validierungsfehler oder Flash. Ein `MANUAL` für die Ursache und `ADMIN` als Akteur prüfen, ob es sie im Ziel schon gibt.
  - **Import:** `note` und `cancelled_at` übernehmen, sobald die Live-Datenbank V49 hat. Vorher müssen beide Spalten im Import fehlen dürfen, oder der Import prüft die Version.
  - **Fertig wenn:** Feature-Tests für die drei erlaubten Wechsel, einen verbotenen, die fehlende Begründung, die Mollie-Stornierung (Fake) und das Stehenbleiben jeder Produktionsstufe; Befund-Tests für die geänderten Regeln. Review vor dem Push, weil Geld und Kundendaten betroffen sind.

- [x] **33 · Bildmodell je Prompt (S bis M)** — Quelle: `232fab35..e7347004`, Migration `Q:backend/migrations/V50__prompt_image_model.sql`
  - **Verhalten:** `prompts.llm` nennt das fal.ai-Modell, aus einer festen Liste: `fal-ai/nano-banana-2/edit` (Standard) oder `openai/gpt-image-2.6/sunburst/edit`. Die Spalte ist `NOT NULL` mit Standard und `CHECK`. Alle anderen Werte werden zum Standard. `prompt_slot_variants.llm` entfällt.
  - **Generator:** Die URL ist `https://fal.run/<model>`. Nano Banana bekommt wie bisher `aspect_ratio`. GPT Image bekommt stattdessen `image_size` (`16:9` → 1376×768, `1:1` → 1024×1024) und `quality: "high"`. Beide kosten einen Coin. Im Ziel: `src/support/fal.rs` und `src/http/handlers/generated_images.rs` (`Prompt::composed_text` liefert dann auch das Modell).
  - **Admin:** Im Prompt-Formular eine Auswahl statt Freitext, ein fehlendes Feld ist der Standard. Das Feld `llm` verschwindet aus Slot-Varianten (Dialog, Liste, Eingabe). Im Shop liefert die Prompt-Liste `llm` nicht aus (prüfen, ob das Ziel es heute ausliefert).
  - **Import:** Dringend. `src/console/legacy_import.sql:207-208` liest `prompt_slot_variants.llm`; nach V50 in der Live-Datenbank scheitert der Import. Die Zuordnung der Prompt-Werte auf die Liste übernimmt das Ziel ebenso wie V50.
  - **Fertig wenn:** Test je Modell mit dem Request-Body (Fake-HTTP), ein Validierungstest für ein unbekanntes Modell, ein Import-Test gegen ein Quellschema mit und ohne V50.

---

## Ohne Paket

- [ ] **31 · Ungemergte Branches der Quelle nachziehen (je M)**
  - Jeder Unterpunkt wird fällig, sobald der Branch in `main` der Quelle liegt.
  - ~~`origin/feat/manual-order-status`~~: am 2026-12-11 gemergt (PR #311), jetzt Punkt 32.
  - ~~`origin/feat/prompt-image-model`~~: am 2026-12-11 gemergt (PR #310), jetzt Punkt 33.
  - `origin/feat/deploy-resilience` (2026-12-02): enthält das `sw.js` aus Punkt 1; den Rest sichten.

---

## Geprüft und belassen

Diese Unterschiede sind bekannt und brauchen keine Arbeit. Sie stehen hier, damit der nächste Vergleich sie nicht neu meldet.

- **Rate-Limits (E3):** Die Zahlen sind gleich, die Zählweise nicht. Das Framework rechnet mit Token-Buckets, die Quelle mit festen Fenstern; Angemeldete zählen je Nutzer statt je IP. Beim Login gilt seit `laravel-rust` 0.7.0 der Framework-Standard: 5 Versuche je Minute für jede Adresse aus demselben Netz, danach alle 12 s einer. Dazu bleibt die Routen-Drossel von 20 je 15 min. Die Quelle sperrt das Konto nach 15 Fehlversuchen 10 min, egal woher sie kommen (`Q:backend/src/modules/account/service.ts:69-70,171-176`). Zusätzlich drosselt das Ziel Checkout und Zahlungs-Neustart auf 20 je 15 min (`src/routes/web.rs:60,63`).
- **`/orders` für Gäste (E4):** Die Seite zeigt einem Gast die Bestellungen seines Gast-Cookies (`src/http/handlers/orders.rs`). In der Quelle leitet die Seite Gäste zum Login (`Q:frontend/src/router/shop.ts:180-183`), die API dahinter liefert Gast-Bestellungen aber ebenfalls aus (`Q:backend/src/modules/order/routes.ts:42-44`).
- **Logs (E1):** Bei `LOG_LEVEL=info` gibt es keine Zeile je Anfrage und keine Warnung bei Rate-Limit- oder CSRF-Ablehnung.
- Admin-Adressen folgen den Ressourcennamen, zum Beispiel `/admin/mugs` statt `/admin/articles/mugs` und `/supplier/production-jobs` statt `/supplier/jobs`. Für alte Lesezeichen wie `/admin/coupons` gibt es [permanente Weiterleitungen](parity-fahrplan.md#paket-3--kompatibilität-nach-tatsächlicher-nutzung) auf die aktuellen Seiten.
- Die Auth-Links haben eine andere Form (`/reset-password/{token}` statt `?token=`). Alte Links sind nach dem Umschalten ohnehin ungültig.
- Die „Neu laden"-Knöpfe der Admin-Listen fehlen; ein Seitenaufruf lädt immer frisch.
- Mails nutzen das Layout des Frameworks, und der Textteil entsteht aus dem HTML. Betreff und Sätze sind gleich. Die Fehlercodes der Outbox heißen anders.
- Der SPOD-Webhook antwortet `text/plain` und ohne Secret mit 403 statt 404.
- Der Dateiname des Admin-Produktions-PDFs lautet `ORD-{order}-supplier-{supplier}.pdf`.
- Originalbilder sind unter `/storage/…` abrufbar, `If-Range` wird nicht ausgewertet, und `image/jpg` wird als Typ angenommen.
- Texte aus Formularen werden getrimmt, auch Prompt-Texte.
- Ein SPOD-Alarm erscheint in der Mail-Zeitleiste der Bestellung.
- Ein unvollständiger aktiver Artikel fehlt im Shop still, statt einen Fehler auszulösen.
- JSON-Anfragen sind auf 2 MB begrenzt. `EMAIL_POLL_INTERVAL_MINUTES` entfällt.
- Zusätze des Ziels: Status `STOPPED` und Dokument-Download je Produktionsjob.

---

## Entscheidungen

Alle entschieden am 2026-12-11.

| Nr. | Frage | Stand |
|---|---|---|
| E1 | Log-Regeln der Quelle übernehmen? | **Nur die Fehlertexte.** Sie können Kundendaten zitieren. Zeile je Anfrage und Warnungen bleiben weg. Punkt 11. |
| E2 | Endet die Sitzung mit dem Browser wie in der Quelle? | **Ja, wie die Quelle.** Punkt 15. |
| E3 | Rate-Limits und Login-Sperre genau wie die Quelle zählen? | **Nein, belassen.** Zahlen und Rate über die Zeit sind gleich; die zusätzlichen Drosseln im Checkout bleiben. Punkt 16 entfällt. |
| E4 | Bleibt `/orders` für Gäste offen? | **Ja, belassen.** Die API der Quelle liefert Gast-Bestellungen ebenfalls aus. Punkt 17 entfällt. |
| E5 | MwSt.-Aufteilung der Rechnung wie die Quelle? | **Erst zählen.** Ohne übernommene Bestellungen mit zwei Sätzen bleibt das Ziel; sonst wie die Quelle. Punkt 22. |
