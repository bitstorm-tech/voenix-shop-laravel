# Fahrplan für Feature-Parity und Produktivwechsel

Ausgangsvergleich vom 11.12.2026 · TypeScript `e7347004` · Laravel Rust `0d490f89`

**Paket 1 ist abgeschlossen.** Scheitert das optionale Speichern der Adresse, erreichen Kunden weiterhin Mollie oder die Bestellbestätigung. Als Nächstes folgen die Checkout-Eingaben und Fehlerfälle aus Paket 2.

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

- [ ] **2.1 Wechsel zwischen Kasse und Warenkorb.** Als Gast und als Kunde Lieferadresse, E-Mail und abweichende Rechnungsadresse bearbeiten. Über „Zurück zum Warenkorb“ die Menge ändern und erneut zur Kasse gehen. Auch die Browsernavigation testen. In der Quelle hält `Q:frontend/src/stores/shop/checkout.ts` die Eingaben, im Ziel initialisiert [Checkout.vue](../resources/js/pages/Shop/Checkout.vue#L48) das Formular aus dem Profil. Bei bestätigtem Verlust die Eingaben während desselben Einkaufs erhalten. Preise, Bestand und Versandländer frisch laden. Nach Logout, Kontowechsel oder Abschluss dürfen fremde oder alte Eingaben keinen neuen Einkauf befüllen.
- [ ] **2.2 Versandländer.** In Checkout und [Profil](../resources/js/pages/Profile/Edit.vue) eine leere Länderliste und einen fehlgeschlagenen Abruf getrennt prüfen. Einen erneuten Abruf anbieten, der eingegebene Adressen erhält. Ohne gültiges Versandland bleibt der Checkout gesperrt. Nach erfolgreichem Abruf muss die Bestellung wieder möglich sein.
- [ ] **2.3 Weitere Ladefehler.** Produktübersicht, Artikel- und Stilauswahl im Wizard sowie Bestellhistorie mit unterbrochener Verbindung und Serverfehler testen. Ersten Seitenaufruf und Inertia-Navigation unterscheiden. Wo die bisherige Wiederholung fehlt, eine passende Wiederholung des Lesezugriffs ergänzen. Keine kostenpflichtige Bildgenerierung oder Bestellung automatisch erneut absenden. Leere Listen von Fehlern unterscheiden.
- [ ] **2.4 Kontomails.** Die Quelle wartet bei Registrierung und E-Mail-Änderung auf die Annahme durch den Anbieter (`Q:backend/src/modules/account/mails.ts`). Das Ziel reiht die Mails in die Queue ein. Fehler beim Einreihen und spätere Ablehnung durch den Anbieter separat simulieren. Prüfen, ob der Nutzer erneut anfordern kann, die bisherige Adresse bis zur Bestätigung gültig bleibt und ein endgültiger Fehler im Betrieb auffällt. Festhalten, ob die asynchrone Rückmeldung ausreicht oder die direkte Rückmeldung wieder erforderlich ist.

### Abnahme

Jeder der vier Fälle hat ein nachvollziehbares Ergebnis. Neue Hinweise sind auf Deutsch und Englisch vorhanden. Die Wiederholung eines fehlgeschlagenen Lesezugriffs verliert keine bereits erfassten Formulardaten.

## Paket 3 · Kompatibilität nach tatsächlicher Nutzung

- [ ] **3.1 Externe Aufrufer erfassen.** Für Skripte, MCP-Clients, gespeicherte Bildlinks und Lieferantenzugänge jeweils alten Pfad, neuen Aufruf, Nutzer und Testfall festhalten. Alte JSON-Endpunkte und neue Inertia-Antworten unterscheiden. Für jeden aktiven Aufrufer entweder den Client umstellen oder eine gezielte Kompatibilitätsroute vorsehen. Den eigenständigen Server `Q:spod-mcp/` mit `spod_read` und `spod_write` separat betrachten.
- [ ] **3.2 MCP prüfen.** Mit einem Test-Token `admin_endpoints` nach Pfad filtern, einen Datensatz lesen, eine gültige und eine ungültige Änderung senden. Die Quelle liefert bei der Pfadabfrage JSON-Schemas der Eingaben. [mcp.rs](../src/support/mcp.rs) listet Methoden, Pfade und Formate. Brauchen Clients die Schemas, diese für die verwendeten Schreibzugriffe liefern und in [tests/mcp.rs](../tests/mcp.rs) gegen die akzeptierten Eingaben prüfen. Zugriff auf Bestellungen und Zugangsdaten muss gesperrt bleiben.
- [ ] **3.3 Alte Lesezeichen.** Die folgende Zuordnung für tatsächlich genutzte Links testen. Bei Weiterleitungen Filter und IDs erhalten, Rollenprüfung am Ziel prüfen und Schleifen ausschließen. Alte Bestätigungs- oder Reset-Links lassen sich durch Weiterleiten allein nicht reaktivieren.

| Alter Pfad | Neuer Pfad |
|---|---|
| `/admin/coupons` | `/admin/promotions` |
| `/admin/articles/mugs` | `/admin/mugs` |
| `/admin/articles/spod` | `/admin/spod-articles` |
| `/admin/articles/categories` | `/admin/article-categories` |
| `/admin/prompts/categories` | `/admin/prompt-categories` |
| `/admin/prompts/slots` | `/admin/prompt-slots` |
| `/admin/logistics` | `/admin/production-jobs` |
| `/admin/logistics/destinations` | `/admin/production-destinations` |
| `/admin/logistics/spod-simulation` | `/admin/spod-simulations` |
| `/admin/magic-coins` | `/admin/magic-coin-requests` |
| `/admin/images/orphans` | `/admin/orphan-images` |
| `/supplier/jobs` | `/supplier/production-jobs` |

- [ ] **3.4 Admin-Bedienung.** Bestellnummer als Zahl und mit `ORD-` suchen, Bestellung öffnen und die PDFs zweier Lieferanten herunterladen. Inhalt und Zuordnung prüfen. Entscheiden, ob der Direktabruf aus der Liste und die separaten Aktualisieren-Schaltflächen wieder gebraucht werden.

### Abnahme

Alle für den Betrieb benötigten Clients und Lieferantenzugänge funktionieren mit dem neuen Shop. Komfortwünsche ohne betroffenen Arbeitsablauf können nach dem Wechsel folgen.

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
