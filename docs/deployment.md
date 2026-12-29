# Deployment auf Sliplane

Die App wird als ein Docker-Image auf Sliplane deployt: ein Multi-Stage-Dockerfile baut die Vite-Assets und das Rust-Release-Binary `voenix-shop`, Sliplane baut das Image bei jedem Push auf `main` und startet es auf eurem Server. Dazu kommen eine PostgreSQL-18-Datenbank und ein Volume für Bilder und Produktions-PDFs.

```mermaid
flowchart LR
    GitHub["GitHub<br/>Push auf main"] --> Build["Docker-Build<br/>Assets + Release-Binary"]
    Browser["Browser<br/>HTTPS-Anfrage"] --> Proxy["Sliplane-Proxy<br/>TLS, *.sliplane.app"]
    subgraph Server["Sliplane-Server"]
        App["App-Container<br/>voenix-shop :8000<br/>migrate --force beim Start"] --> Volume["Volume<br/>/app/storage/app"]
        Worker["Worker-Container<br/>queue:work"] --> Volume
        Scheduler["Scheduler-Container<br/>schedule:work"] --> Volume
    end
    Build --> App
    Build --> Worker
    Proxy --> App
    App --> Postgres["PostgreSQL 18<br/>Managed DB"]
    Worker --> Postgres
    Scheduler --> Postgres
```

Anfragen laufen über den Sliplane-Proxy (HTTPS) in den Container; Dateien liegen im Volume, alle übrigen Daten in PostgreSQL.

## Überblick

Was die App zur Laufzeit braucht (laut `deployment.md` der installierten `laravel-rust` 0.7.0):

- **Binary** `voenix-shop` – enthält Code und Migrationen (`database/migrations`, `database/schema` werden einkompiliert).
- **`public/`** mit den gebauten Assets aus `npm run build` (`public/build/`).
- **`resources/views/`** mit der Root-View `app.html`.
- **`lang/`** mit den deutschen Texten für Meldungen des Frameworks, etwa beim Login. Fehlt der Ordner, erscheinen sie auf Englisch.
- **`storage/app`** – drei Disks, alle im selben persistenten Volume, sonst sind die Dateien nach jedem Deploy weg:
    - `storage/app/public` (`public`-Disk): Beispielbilder von Tassen-Varianten und Prompts, Bilder aus dem SPOD-Katalog-Sync, alle als WebP. Der Shop zeigt sie verkleinert über `/api/images/{breite}/...`; `/storage/...` liefert weiter das Original.
    - `storage/app/private` (`local`-Disk): die Druckbilder der Kunden (`print-images/`) und die Produktions-PDFs (`production-artifacts/`). Nicht öffentlich erreichbar; Druckbilder sieht nur ihr Besitzer (`/print-images/{breite}/{id}`) und ein Admin.
    - `storage/app/cache` (`image-cache`-Disk): die Verkleinerungen der Bilder. Darf jederzeit gelöscht werden, sie entstehen bei der nächsten Anfrage neu.
- **PostgreSQL** – Sessions, Cache und Queue laufen über die Datenbank (`SESSION_DRIVER`, `CACHE_STORE`, `QUEUE_CONNECTION=database`), Redis wird nicht gebraucht.

Dazu kommt ein **Queue-Worker**: Er verschickt die Konto-Mails und führt den SPOD-Katalog-Sync aus, der Bilder auf der `public`-Disk speichert; deshalb hängt der Worker am selben Volume. Dazu kommt ein **Scheduler**, der den laufenden Betrieb trägt (Liste im Abschnitt [Scheduler](#scheduler)): Zahlungsabgleich, die ganze Produktion mit PDFs und SPOD, die Mail-Outbox und den SPOD-Bestand. Er liest die Druckbilder der App, deshalb hängt auch er am selben Volume.

## Voraussetzungen

- [ ] **Sliplane-Server** anlegen (Standort z. B. Deutschland). Der Rust-Release-Build läuft beim Deploy; plant mindestens 4 GB RAM ein. Bricht der Build mit „Killed“/OOM ab, Server vergrößern oder das Image in GitHub Actions bauen (siehe Troubleshooting).
- [ ] **GitHub-App von Sliplane** für das Repo freischalten („Configure Repository Access“ beim Anlegen des Service; benötigt Admin-Rechte am Repo).
- [ ] **`APP_KEY` für Produktion** lokal erzeugen und nur in Sliplane als Secret speichern – nie den lokalen Key wiederverwenden:

    ```shell
    cargo run -- key:generate --show
    ```

- [ ] **Domain** (optional) – ohne eigene Domain bekommt der Service eine kostenlose `*.sliplane.app`-Adresse.
- [ ] **Sliplane-CLI** (optional): `sliplane auth` einmalig, danach `sliplane logs`, `sliplane ssh` usw.

## Änderungen im Repo

Diese drei Dateien sind bereits im Repo: `Dockerfile`, `.dockerignore` und die `trust_proxies`-Zeile in `src/app.rs`.

### Dockerfile (im Repo-Root)

Stufe 1 baut die Assets mit Node 24 (wie die CI), Stufe 2 das Release-Binary, Stufe 3 holt `wormhole-rs` (für Schritt 5 des [Umschaltens](#ablauf); die Release-Datei mit geprüfter Prüfsumme, auf anderen Architekturen aus dem Quellcode), Stufe 4 ist ein schlankes Debian-Image ohne Toolchain. Die App nutzt rustls, deshalb reicht `ca-certificates` – kein OpenSSL nötig.

```dockerfile
# syntax=docker/dockerfile:1

ARG WORMHOLE_RS_VERSION=0.8.1
ARG WORMHOLE_RS_AMD64_SHA256=bc5f2491fa483237a7f2b194b1083a21c47b76513a72695dc8cefd55602db1a4

FROM node:24-slim AS assets
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
RUN npm run build

FROM rust:1-trixie AS app
WORKDIR /app
# .cargo/config.toml otherwise puts build artifacts outside the project...
ENV CARGO_BUILD_BUILD_DIR=/app/target
COPY . .
RUN cargo build --release --locked

# Moves files between containers, as when switching over from the old shop; built from source off amd64...
FROM rust:1-trixie AS wormhole
ARG WORMHOLE_RS_VERSION
ARG WORMHOLE_RS_AMD64_SHA256
RUN if [ "$(dpkg --print-architecture)" = "amd64" ]; then \
        curl -fsSL -o /tmp/wormhole-rs.tgz "https://github.com/magic-wormhole/magic-wormhole.rs/releases/download/${WORMHOLE_RS_VERSION}/magic-wormhole-cli-x86_64-unknown-linux-gnu.tgz" \
        && echo "${WORMHOLE_RS_AMD64_SHA256}  /tmp/wormhole-rs.tgz" | sha256sum -c - \
        && tar -xzf /tmp/wormhole-rs.tgz -C /usr/local/bin wormhole-rs; \
    else \
        cargo install --locked --version "${WORMHOLE_RS_VERSION}" --root /usr/local magic-wormhole-cli; \
    fi

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --user-group --home-dir /app --shell /usr/sbin/nologin app
WORKDIR /app
COPY --from=wormhole /usr/local/bin/wormhole-rs /usr/local/bin/wormhole-rs
RUN ln -s /usr/local/bin/wormhole-rs /usr/local/bin/wormhole
COPY --from=app /app/target/release/voenix-shop ./voenix-shop
COPY --from=assets /app/public ./public
COPY resources/views ./resources/views
COPY lang ./lang
# Baked in with their owner: Docker copies them into an empty volume mounted at storage/app...
RUN mkdir -p storage/app/public storage/app/private storage/app/cache storage/logs \
    && chown -R app:app storage
USER app

ENV APP_ENV=production \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000
EXPOSE 8000

# The app answers only the host of APP_URL. Worker and scheduler run this image without a server:
# a refused connection (curl exit 7) is healthy there, and in the app only while it starts...
HEALTHCHECK --interval=30s --timeout=5s --start-period=60s --retries=3 \
    CMD host="${APP_URL#*://}"; \
        curl -fsS -m 4 -o /dev/null -H "Host: ${host%%/*}" "http://127.0.0.1:${SERVER_PORT}/api/ready"; \
        status=$?; [ $status -eq 0 ] || [ $status -eq 7 ]

CMD ["sh", "-c", "./voenix-shop migrate --force && exec ./voenix-shop"]
```

Sliplane hat keinen separaten Release-Schritt, deshalb laufen die Migrationen im `CMD` vor dem Serverstart. Das ist sicher, solange nur eine Instanz läuft. `exec` sorgt dafür, dass der Server `SIGTERM` direkt bekommt und sauber herunterfährt.

Der Container läuft als Nutzer `app` (UID 10001), nicht als root. Ein leeres Volume bekommt beim ersten Mount die Verzeichnisse samt Besitzer aus dem Image. Ein Volume, in das schon ein root-Container geschrieben hat, muss einmal umgestellt werden, bevor das erste Image mit `USER app` startet (siehe [Volume auf den Nicht-Root-Nutzer umstellen](#volume-auf-den-nicht-root-nutzer-umstellen)).

Der `HEALTHCHECK` fragt alle 30 s `/api/ready`. Anders als `/up` prüft es die Datenbank (`SELECT 1`, höchstens 2 s) und antwortet sonst `503`. Weil die App in Produktion nur den Host aus `APP_URL` beantwortet, schickt der Check diesen Host mit. Worker und Scheduler nutzen dasselbe Image ohne Server; dort gilt „nichts lauscht" als gesund.

**Start-Prüfung:** Mit `APP_ENV=production` verweigert die App den Start, auch für `migrate` und alle anderen Befehle, und nennt jede fehlerhafte Variable:

- `MAIL_FROM_ADDRESS` fehlt, obwohl `MAIL_MAILER` nicht `log` ist; `SWEEGO_API_KEY` fehlt bei `MAIL_MAILER=sweego`,
- `GENERATOR_API_KEY` fehlt ohne `GENERATOR_DUMMY_MODE=true`,
- `MOLLIE_API_KEY` fehlt oder `MOLLIE_WEBHOOK_SECRET` ist kürzer als 16 Zeichen,
- `PRODUCTION_SPOD_WEBHOOK_SECRET` ist gesetzt, aber kürzer als 32 Zeichen oder ohne `OPERATIONS_ALERT_EMAIL`,
- `OPERATIONS_ALERT_EMAIL` ist keine kommagetrennte Liste gültiger Adressen,
- `APP_URL` nutzt kein HTTPS und ist nicht `localhost`,
- `LOG_FORMAT` ist nicht `json`,
- es gibt ein SPOD-Produktionsziel, aber kein `PRODUCTION_SPOD_WEBHOOK_SECRET`,
- ein Speicherordner unter `storage/app` lässt sich nicht anlegen oder nicht beschreiben, meist ein vergessener `chown` (siehe [Volume auf den Nicht-Root-Nutzer umstellen](#volume-auf-den-nicht-root-nutzer-umstellen)).

Danach loggt sie eine Zusammenfassung ohne Geheimnisse (`startup configuration`, mit Mollie-Modus `live`/`test`) und warnt, wenn `APP_URL` HTTPS nutzt und `MAIL_MAILER=log` oder `GENERATOR_DUMMY_MODE=true` gesetzt ist oder die Datenbankverbindung nicht verschlüsselt ist. Die letzte Warnung ist beim Postgres-Container im privaten Netz von Sliplane erwartet.

Lokal getestet am 3.12.2026 mit einer `postgres:18-alpine`: Der Build klappt (Runtime-Image ca. 60 MB), alle 15 Migrationen laufen beim Start, `/up`, Startseite und `/build/assets/...` liefern `200`. `/up` antwortet unabhängig vom Host, deshalb klappt Sliplanes Health check auch vor dem Setzen der Domain. `/api/health` antwortet wie `/up` ohne Datenbank, mit `{"status":"ok"}`; den Pfad kennen Monitore des alten Shops. Lokal selbst ausprobieren; `APP_ENV=local` überspringt die Start-Prüfung:

```shell
docker build -t voenix-shop .
docker run --rm -p 8000:8000 -e APP_ENV=local -e APP_KEY=base64:... -e APP_URL=http://localhost:8000 -e DATABASE_URL=postgres://... voenix-shop
```

### .dockerignore

Hält lokale Builds, Secrets und Uploads aus dem Build-Kontext:

```
.git
.env
target
node_modules
public/build
public/hot
bootstrap/ssr
storage/app/public/*
storage/app/private/*
storage/app/cache/*
storage/logs/*
```

### Proxy vertrauen (src/app.rs)

Sliplane terminiert HTTPS in seinem Proxy. Ohne Trusted Proxy sieht die App jede Anfrage als `http://` von der Proxy-IP – erzeugte URLs wären `http://`, und Rate-Limits (z. B. beim Login) würden alle Nutzer gemeinsam treffen. In `with_middleware` ergänzen:

```rust
middleware.trust_proxies(["*"]);
```

`"*"` ist vertretbar, weil der Container nur über den Sliplane-Proxy erreichbar ist. Der Proxy setzt in `X-Forwarded-For` nur die echte IP des Aufrufers; ein vom Client mitgeschickter Wert kommt nicht durch (geprüft, Entscheidung E4 in `docs/porting-todo.md`). Rate-Limits treffen also den einzelnen Aufrufer.

## Datenbank

Empfehlung: eine Managed PostgreSQL von Sliplane. Sie läuft auf PostgreSQL 18 (wie die CI) und bringt Point-in-Time-Restore mit – für einen Shop mit Bestellungen wichtiger als die paar Euro Ersparnis.

| Option | Kosten | Backups | Verbindung |
| --- | --- | --- | --- |
| **Managed PostgreSQL** (empfohlen) | extra, separat zum Server abgerechnet | Point-in-Time-Restore (`sliplane postgres restore`) | öffentlicher Host `….sliplane.app`, TLS-Pflicht |
| **Postgres-Container** auf dem Server | im Serverpreis enthalten | tägliche Volume-Backups, 7 Tage; laut Sliplane bei laufender DB evtl. inkonsistent | interner Hostname, kein TLS |

### Managed PostgreSQL

1. Dashboard → **Databases** → **Create Database**: Name, Region (dieselbe wie der Server), Größe wählen. Provisionierung dauert ca. 30 Sekunden.
2. Die **Connection URI** kopieren. Sie hat die Form `postgres://USER:PASSWORD@HOST:PORT/DATABASE?sslmode=verify-full&sslrootcert=system`.
3. Unverändert als `DATABASE_URL` im App-Service verwenden. Seit `laravel-rust` 0.7.0 versteht die App auch `sslrootcert=system` und prüft damit Zertifikat und Hostnamen (am 29.12.2026 gegen eine lokale PostgreSQL 18 mit TLS getestet, nicht gegen Sliplane).

### Alternative: Postgres-Container

1. Im Projekt **Deploy App** → Preset **PostgreSQL** (oder Image `postgres:18-alpine`) auf demselben Server, **ohne** öffentlichen Port.
2. Volume an `/var/lib/postgresql` mounten, `POSTGRES_PASSWORD` und `POSTGRES_DB=voenix_shop` setzen.
3. In der App `DATABASE_URL=postgres://postgres:<passwort>@<interner-hostname>:5432/voenix_shop` – den internen Hostnamen zeigt Sliplane in den Service-Settings der Datenbank.

## App-Service anlegen

Im Projekt **Deploy App** → **Add service** → **GitHub** und das Formular so ausfüllen:

| Feld | Wert |
| --- | --- |
| Repository / Branch | `voenix-shop-laravel` / `main` |
| Dockerfile Path | `Dockerfile` |
| Docker context | `/` |
| Expose Service | an, Protokoll HTTP (lässt sich später nicht ändern) |
| Health check route | `/up` (Sliplane prüft per IP; `/api/ready` würde mit `400` abgelehnt, weil der Host nicht zu `APP_URL` passt) |
| Volume | neues Volume, z. B. `voenix-uploads`, gemountet an `/app/storage/app` |
| Override CMD | leer lassen |

### Umgebungsvariablen

Am schnellsten als `.env`-Block einfügen. `APP_KEY`, `DATABASE_URL`, `SWEEGO_API_KEY`, `GENERATOR_API_KEY`, `MOLLIE_API_KEY`, `MOLLIE_WEBHOOK_SECRET` und `PRODUCTION_SPOD_WEBHOOK_SECRET` als Secret markieren.

```ini
APP_NAME="Voenix Shop"
APP_ENV=production
APP_DEBUG=false
APP_KEY=base64:...
APP_URL=https://<service>.sliplane.app
PORT=8000
SERVER_HOST=0.0.0.0
SERVER_PORT=8000

LOG_CHANNEL=stderr
LOG_LEVEL=info
LOG_FORMAT=json

DB_CONNECTION=postgres
DATABASE_URL=postgres://...

SESSION_DRIVER=database
SESSION_LIFETIME=1440
SESSION_EXPIRE_ON_CLOSE=true
CACHE_STORE=database
QUEUE_CONNECTION=database
FILESYSTEM_DISK=local

MAIL_MAILER=sweego
MAIL_FROM_ADDRESS=<absender>@<eure-domain>
MAIL_FROM_NAME="Voenix Shop"
SWEEGO_API_KEY=...
GENERATOR_API_KEY=...
MOLLIE_API_KEY=live_...
MOLLIE_WEBHOOK_SECRET=<zufällig, mindestens 16 Zeichen>
OPERATIONS_ALERT_EMAIL=<betrieb>@<eure-domain>
PRODUCTION_SPOD_WEBHOOK_SECRET=<zufällig, mindestens 32 Zeichen>
# PRODUCTION_SPOD_WEBHOOK_BASE_URL=https://<öffentliche-adresse>
SMS_SENDER=log
INERTIA_SSR=false
```

- `APP_KEY` verschlüsselt die Cookies, die Outbox-Mails und die SFTP-Passwörter und SPOD-Tokens der Produktionsziele. Ohne ihn sind diese Zugangsdaten nicht mehr lesbar: den Schlüssel außerhalb von Sliplane an einem zweiten sicheren Ort sichern. Bei einem Wechsel den alten Schlüssel in `APP_PREVIOUS_KEYS` eintragen, damit gespeicherte Werte lesbar bleiben.
- `APP_URL` muss genau die Adresse sein, unter der der Shop erreichbar ist: In Produktion beantwortet die App nur Anfragen für diesen Host (andere bekommen `400`).
- `PORT=8000` sagt Sliplane, wohin es routet; `SERVER_PORT` sagt es der App. Beide müssen übereinstimmen.
- Mails gehen über Sweego. Konto-Mails (Bestätigungs-Links, Passwort-Reset, Lieferanten-Einladungen, E-Mail-Wechsel) verschickt der Queue-Worker, alle Bestell- und Betriebsmails (Bestellbestätigung, Versand, Produzenten-PDFs, Alerts, Magic Coins) der Scheduler über die Outbox. Die Absenderadresse muss in Sweego als Domain verifiziert sein. Mit `MAIL_MAILER=log` werden Mails nur geloggt – dann kann sich niemand registrieren, weil der Bestätigungslink nie ankommt.
- `GENERATOR_API_KEY` ist der fal.ai-Key für die Bildgenerierung und die Hintergrundentfernung im Admin. `GENERATOR_DUMMY_MODE=true` gibt stattdessen jedes Bild unverändert zurück (nur lokal). `GENERATOR_GLOBAL_MAX_PER_HOUR` (Default 200) begrenzt die Generierungen aller Besucher zusammen.
- `MOLLIE_API_KEY` ist der Mollie-Key (`test_...` zum Ausprobieren). Mollie ruft den Webhook unter `APP_URL/api/payments/webhook/<MOLLIE_WEBHOOK_SECRET>` auf; ist das Secret kürzer als 16 Zeichen, wird jeder Webhook mit `403` abgelehnt und Zahlungen kommen nur über den Abgleich des Schedulers an.
- `OPERATIONS_ALERT_EMAIL` (kommagetrennt) bekommt eine Mail bei jeder neuen Magic-Coins-Anfrage, bei jedem SPOD-Job, der einen Menschen braucht, und bei jedem neuen Betriebsbefund (hängende Zahlung, Produktion oder Mail). Bleibt die Variable leer, erscheint all das nur im Admin, es lässt sich kein SPOD-Ziel speichern, und mit gesetztem `PRODUCTION_SPOD_WEBHOOK_SECRET` startet die App nicht.
- `PRODUCTION_SPOD_WEBHOOK_SECRET` (mindestens 32 Zeichen) ist der geheime Pfadteil des Webhooks, den SPOD aufruft; ohne ihn lässt sich kein SPOD-Ziel speichern und kein SPOD-Job abschicken. `PRODUCTION_SPOD_WEBHOOK_BASE_URL` nur setzen, wenn SPOD den Shop unter einer anderen Adresse als `APP_URL` erreicht.
- `LOG_FORMAT=json` ist Pflicht, sonst startet die App nicht. Die Webhook-Secrets von Mollie und SPOD und die Tokens der Bestell-, Reset- und Bestätigungslinks stehen im Pfad. Jede Logzeile einer Anfrage trägt ihren Pfad; nur im JSON-Format ersetzt die App ihn durch das Routenmuster (`/api/payments/webhook/{secret}`), im Text-Format stünde das Secret daneben. Aus demselben Grund `laravel::request` nicht auf `debug` stellen: Die Zeile je Anfrage nennt den echten Pfad.
- Änderungen an Variablen wirken erst nach **Save and redeploy**.

**Deploy** starten. Der erste Build dauert wegen des Rust-Release-Builds einige Minuten; Fortschritt im Dashboard oder mit `sliplane logs <service> --follow`.

Hinweis: Mit Volume macht Sliplane kein Zero-Downtime-Deploy – der alte Container stoppt, bevor der neue startet. Rechnet pro Deploy mit einigen Sekunden Ausfall.

### Probeumgebung per CLI

Legt Datenbank und App unter einer Testadresse an, für den [Probelauf](#probelauf) mit echten Daten. Die Befehle brauchen einen Login mit Schreibrechten (`sliplane auth login`) und laufen auf dem Rechner, der die Geheimnisse behalten soll.

**Worker und Scheduler hier nicht anlegen.** Nach dem Import kennt die App die echten Lieferantenziele und Kundenadressen. Erst diese beiden Dienste verschicken Aufträge und Mails.

1. Datenbank anlegen und die Connection URI aus dem Dashboard kopieren:

    ```shell
    sliplane postgres create voenix-shop-neu-db --instance-type starter --region ger --version 18 --database-name voenix_shop
    ```

2. Variablen vorbereiten. Die CLI übernimmt Werte wörtlich, deshalb stehen hier keine Anführungszeichen. `APP_KEY` zusätzlich im Passwortmanager sichern:

    ```shell
    (umask 077; cat > ~/voenix-neu.env <<EOF
    APP_NAME=Voenix Shop
    APP_ENV=production
    APP_DEBUG=false
    APP_KEY=base64:$(openssl rand -base64 32)
    APP_URL=https://voenix-shop-neu.sliplane.app
    PORT=8000
    SERVER_IDLE_TIMEOUT=0
    LOG_CHANNEL=stderr
    LOG_LEVEL=info
    LOG_FORMAT=json
    DB_CONNECTION=postgres
    DATABASE_URL=HIER_CONNECTION_URI
    SESSION_DRIVER=database
    SESSION_LIFETIME=1440
    SESSION_EXPIRE_ON_CLOSE=true
    CACHE_STORE=database
    QUEUE_CONNECTION=database
    FILESYSTEM_DISK=local
    MAIL_MAILER=log
    GENERATOR_DUMMY_MODE=true
    MOLLIE_API_KEY=HIER_TEST_KEY
    MOLLIE_WEBHOOK_SECRET=$(openssl rand -hex 24)
    OPERATIONS_ALERT_EMAIL=HIER_BETRIEBSADRESSE
    PRODUCTION_SPOD_WEBHOOK_SECRET=$(openssl rand -hex 24)
    SMS_SENDER=log
    INERTIA_SSR=false
    EOF
    )
    ```

    Danach die drei `HIER_…`-Werte in der Datei ersetzen. Für Mollie nur einen `test_…`-Schlüssel verwenden.

3. App anlegen:

    ```shell
    sliplane service create voenix-shop-neu --project "Voenix.Shop Prod" --server voenix-shop-prod \
      --repo https://github.com/bitstorm-tech/voenix-shop-laravel --branch main --auto-deploy=false \
      --public --healthcheck /up --volume voenix-shop-neu-data:/app/storage/app --env-file ~/voenix-neu.env
    ```

4. `sliplane service show voenix-shop-neu` zeigt die Adresse unter `Hostname`. Weicht sie von `APP_URL` ab, `APP_URL` anpassen, sonst antwortet jede Seite mit `400`. Danach müssen `/up` und `/api/ready` `200` liefern und die Logs `startup configuration` mit `mollie_mode="test"` zeigen. Die Warnungen zu `MAIL_MAILER=log` und `GENERATOR_DUMMY_MODE=true` sind hier gewollt.

### Volume von `/app/storage/app/public` auf `/app/storage/app` umhängen

Ältere Deployments mounten das Volume nur an `/app/storage/app/public`. Dann liegen Druckbilder und Produktions-PDFs im Container und sind nach jedem Deploy weg, und der Scheduler sieht die Druckbilder der App nicht. Beim Umhängen wird die Wurzel des Volumes zu `storage/app`, deshalb müssen die vorhandenen Dateien vorher in einen Unterordner `public/` umziehen:

1. Shell in der App öffnen (`sliplane ssh <app>`) und im Volume aufräumen. Die Bilder sind danach bis zum Redeploy unter `/storage/...` nicht erreichbar:

    ```shell
    cd /app/storage/app/public
    mkdir public
    find . -mindepth 1 -maxdepth 1 ! -name public -exec mv {} public/ \;
    ```

2. Die Druckbilder und PDFs, die noch im Container liegen, ins Volume retten. Das in App, Worker und Scheduler ausführen, weil jeder Container seine eigenen hat; vorhandene Dateien werden nicht überschrieben:

    ```shell
    mkdir -p /app/storage/app/public/private
    cp -a --update=none /app/storage/app/private/. /app/storage/app/public/private/
    ```

3. In App, Worker und Scheduler unter **Volumes** den Mount-Pfad auf `/app/storage/app` ändern und neu deployen.
4. Prüfen: `ls /app/storage/app` zeigt in allen drei Containern `public` und `private`, und ein Beispielbild lädt wieder unter `/storage/...`.

### Volume auf den Nicht-Root-Nutzer umstellen

Bis Paket 10 liefen die Container als root, und alles im Volume gehört root. Der Nutzer `app` (UID 10001) könnte dort keine Bilder und PDFs mehr schreiben. Deshalb **vor** dem ersten Deploy mit `USER app` einmal in der noch laufenden App, als root:

```shell
sliplane ssh <app>
chown -R 10001:10001 /app/storage/app
```

Ist das Image mit `USER app` schon live, hat die Shell keine root-Rechte mehr. Dann den Commit vor Paket 10 redeployen, den `chown` ausführen und wieder `main` deployen.

## Migrationen, Seeder und Worker

Migrationen laufen automatisch bei jedem Containerstart der App (`CMD` im Dockerfile). Der Seeder ist ein manueller Schritt, der Worker ein zweiter Service.

Jede Datenbanksitzung bricht ein Statement nach 30 s ab (`statement_timeout` in `src/config/database.rs`), auch die der Migrationen. Eine Migration, die eine große Tabelle umschreibt, muss das Limit in ihrer Transaktion selbst aufheben (`SET LOCAL statement_timeout = 0`), sonst scheitert sie, und die App startet nicht. `legacy:import` tut das schon.

### Seeder – einmalig und mit Vorsicht

Der Default-Seeder in `database/seeders/mod.rs` legt die Stammdaten an (MwSt., Lieferanten, Kategorien, Prompt-Slots; die acht Versandländer kommen schon aus einer Migration), aber auch `test@example.com` und `admin@example.com` mit dem Factory-Passwort. Er ist nicht idempotent: ein zweiter Lauf scheitert am Unique-Index auf `email`.

1. Shell im laufenden Container öffnen (SSH muss für den Service aktiviert sein):

    ```shell
    sliplane ssh <service>
    ./voenix-shop db:seed --force
    ```

2. Sofort danach als `admin@example.com` einloggen und unter `/profile` Passwort und E-Mail ändern – oder den Test-User und das Admin-Konto vorher im Seeder durch echte Daten ersetzen.

### Queue-Worker

Ohne Worker bleiben Mails und ein gestarteter SPOD-Katalog-Sync in der Queue liegen. Einen zweiten Service aus demselben Repo auf demselben Server anlegen:

| Feld | Wert |
| --- | --- |
| Expose Service | aus |
| Volume | dasselbe Volume wie die App (`voenix-uploads`), ebenfalls an `/app/storage/app` |
| Override CMD | `./voenix-shop queue:work --concurrency=4` |
| Umgebungsvariablen | dieselben wie die App |

`--concurrency=4` lässt den Worker vier Jobs gleichzeitig bearbeiten. Ein Katalog-Sync belegt einen Platz bis zu 3 Stunden; ohne die Parallelität warteten Bestätigungs- und Reset-Mails so lange hinter ihm.

Ein Deploy startet auch den Worker neu, damit er den neuen Code ausführt. Ein laufender Sync wird dabei abgebrochen; nach spätestens fünf Minuten zeigt der Admin ihn als gestoppt, und er lässt sich neu starten. Deploys also nicht mitten in einen Sync legen.

**Kontomails prüfen.** Bei Registrierung und E-Mail-Wechsel bestätigt der Shop nur, dass der Versand vorgemerkt ist. Scheitert schon das Einreihen, steht der Fehler im App-Log. Der Nutzer kann die Bestätigung unter `/verify-email` oder die Adressänderung unter `/profile` erneut anfordern. Die bisherige E-Mail-Adresse bleibt bis zur Bestätigung gültig.

Endgültige Ablehnungen nach dem Einreihen meldet der Worker. Mit `./voenix-shop queue:failed` die Einträge in `failed_jobs` kontrollieren und neue Fehler im Worker-Log überwachen. Die Operations-Befunde der Bestellmail-Outbox decken diese Queue nicht ab. Bei abgelaufenen oder ersetzten Links nach Behebung der Ursache einen neuen Link anfordern.

### Scheduler

Ohne Scheduler bleiben bezahlte Bestellungen liegen: keine Produktion, keine Bestell- und Versandmails. Er führt aus (`src/console/mod.rs`):

| Aufgabe | Takt | Was sie tut |
| --- | --- | --- |
| `operations` | alle 5 min | gleicht Mollie-Zahlungen ab, deren Webhook nicht ankam, und meldet hängende Zahlungen, Produktion und Mails als Befund an `OPERATIONS_ALERT_EMAIL` |
| `production` | jede Minute | die ganze Produktion: Druck-PDFs aus den Druckbildern bauen, an SFTP-Ziele liefern, SPOD-Jobs abschicken und verfolgen |
| `outbox` | jede Minute | verschickt die Bestell- und Betriebsmails der Outbox, mit Wiederholungen |
| `spod-stock` | alle 5 min | gleicht den SPOD-Lagerbestand ab |

Einen weiteren Service wie den Worker anlegen, mit demselben Volume an `/app/storage/app` und dieser Override CMD:

```shell
sh -c "./voenix-shop schedule:clear-cache && exec ./voenix-shop schedule:work"
```

Sliplane hat keine Cron-Jobs; `schedule:work` ruft `schedule:run` jede Minute selbst auf. Die Framework-Doku nennt es für lokale Entwicklung, als Dauerprozess im Container erfüllt es denselben Zweck wie der Cron-Eintrag.

Jede Aufgabe hält während ihres Laufs eine Sperre in der Datenbank (`cache_locks`), damit sie nicht doppelt läuft. Stirbt der Scheduler mitten in einem Lauf, etwa weil ein Deploy ihn nach der Gnadenfrist hart beendet, bleibt die Sperre bis zu ihrem Ablauf liegen: bei `production` 2 h, bei `operations` und `outbox` 30 min, bei `spod-stock` 1 h. So lange stünden Produktion und Mails still. Deshalb löscht `schedule:clear-cache` beim Start alle Sperren. Das ist nur sicher, weil nie zwei Scheduler gleichzeitig laufen: Mit Volume stoppt Sliplane den alten Container, bevor der neue startet (siehe Hinweis unter [Umgebungsvariablen](#umgebungsvariablen)). Deshalb nie einen zweiten Scheduler-Service anlegen.

## Umstieg von der TypeScript-Version

**Quelle zuerst prüfen.** Diese Anleitung gilt für den TypeScript-Shop. Beim Go-Shop v1 hat `voenix.schema_migrations` die Spalten `version` und `dirty`. Dessen Stand 40 gehört zu einer anderen Migrationsreihe. In diesem Fall hier abbrechen und den [Befund zur Datenkopie](parity-fahrplan.md#nachtrag-zur-datenkopie) beachten.

Der [Importer](../src/console/legacy_import.rs) ersetzt die Shop-Daten im Ziel. Er liest das dort wiederhergestellte Schema `voenix` und akzeptiert als höchste Migration **V48, V49 oder V50**. Andere Stände werden abgelehnt. Die [Zuordnung](../src/console/legacy_import.sql) erwartet V50. Der Importer ergänzt in der Kopie nur die fehlenden Schritte für die gelesenen Spalten.

| Quelle | Behandlung beim Import |
| --- | --- |
| V48 | Statusnotiz und Produktionsstopp kommen leer hinzu. Danach gilt derselbe Modellabgleich wie bei V49. |
| V49 | Vorhandene Notizen und Stoppzeitpunkte bleiben erhalten. Fehlende und unbekannte Prompt-Modelle werden Nano Banana 2. Die beiden gültigen Modellwerte bleiben erhalten. Das alte Modell der Slot-Variante entfällt. |
| V50 | Modell, Notizen und Stoppzeitpunkte werden direkt übernommen. |

Die Änderungen laufen in einer Transaktion. Bei einem Fehler bleibt das wiederhergestellte Schema für die Diagnose erhalten. Nach Erfolg löscht der Importer `voenix` **im Ziel**. Dump und Dateiarchiv bis zur Abnahme getrennt und geschützt aufbewahren.

### Probelauf

1. Eine freigegebene Kopie von Datenbank und Dateien vom selben Schreibstopp verwenden. Zeitpunkt, Quellversion und beide Commits festhalten. Pro Lauf eine eigene leere Datenbank migrieren und ein leeres Volume verwenden. Keine Seeder ausführen.
2. Nur lokale Testadressen verwenden. Worker, Scheduler und Webhook-Zustellung abschalten. Ausgehende Verbindungen zu Anbietern und Lieferanten sperren, auch für im Dump hinterlegte Ziele. Keine Live-Schlüssel für Mail, Zahlungen oder Bilddienste einsetzen. Den alten Schlüssel zum Öffnen der Produktionsziele nur am Passwortprompt eingeben.
3. [Schritte 3–5](#ablauf) auf der Kopie ausführen. Für lokale Tests das Archiv direkt kopieren. Zeiten für Dump und Wiederherstellung, Import, Dateitransfer und Kontrolle getrennt messen. Tabellenzahlen, Warnungen und Dateizahlen je Ordner festhalten. Bei Abweichungen Ursache klären und mit einer frischen Kopie wiederholen.
4. Vor jeder Benutzeranfrage die [Rückschaltung](#rückschaltung) an der Testdomain üben. Erst danach im isolierten Ziel mit Testkonten die [acht Stichproben](parity-fahrplan.md#stichproben-nach-dem-import) prüfen. Schon eine Anmeldung kann den Passwort-Hash ändern. Keine Zahlungsnachprüfung und keinen Versand auslösen. Die Schritte 6–8 gehören zum Produktivwechsel.

#### Verluste vor dem Import zählen

Auf der eingespielten Kopie vor `legacy:import` ausführen. Nur Summen protokollieren. Die Gastwerte zählen aktive Körbe und positive Guthaben separat. Eine Person kann in beiden Zahlen vorkommen.

```sql
SELECT
  (SELECT count(*) FROM voenix.carts
   WHERE guest_session_token IS NOT NULL AND status = 'ACTIVE') AS gastkoerbe,
  (SELECT count(*) FROM voenix.magic_coins
   WHERE guest_session_token IS NOT NULL AND balance > 0) AS gastguthaben,
  (SELECT coalesce(sum(balance), 0) FROM voenix.magic_coins
   WHERE guest_session_token IS NOT NULL) AS gastcoins,
  (SELECT count(*) FROM voenix.cart_items WHERE print_image_id IS NULL) AS ohne_druckbild,
  (SELECT count(*) FROM voenix.operations_findings WHERE subject_type = 'EMAIL') AS mailbefunde,
  (SELECT count(*) FROM voenix.email_jobs
   WHERE sent_at IS NULL AND failed_permanently_at IS NULL) AS mails_offen,
  (SELECT count(*) FROM voenix.email_jobs WHERE failed_permanently_at IS NOT NULL) AS mails_gescheitert,
  (SELECT count(*) FROM voenix.access_tokens) AS mcp_tokens;
SELECT purpose, count(*) FROM voenix.account_tokens
WHERE expires_at > now() GROUP BY purpose ORDER BY purpose;
```

Offene Mails vor dem Wechsel abarbeiten, endgültig gescheiterte einzeln klären. Die Quelle speichert Sitzungen im Cookie. Aus der Datenbank ergeben sich weder die Zahl aktiver Sitzungen noch die Länge der Passwörter hinter den Hashes.

### Ablauf

1. **Ziel isolieren.** Neue App und Datenbank bereitstellen, Migrationen ausführen und öffentliche Zugriffe sperren. Worker und Scheduler bleiben aus. In der Service-Konfiguration prüfen, dass `DATABASE_URL` auf dasselbe Ziel wie `NEUE_DATABASE_URL` zeigt. Zugangsdaten nicht protokollieren.
2. **Quelle anhalten.** Schreibzugriffe sperren, Mail-Queue leeren und laufende Aufträge erfassen. Die alte App einschließlich eingebauter Worker stoppen. Datenbank und Dateien gemeinsam sichern. Alten Dienst, Konfiguration und Volume für eine Rückkehr erhalten.
3. **Ziel prüfen und altes Schema einspielen.** In einem Terminal mit den PostgreSQL-18-Client-Tools beide Verbindungen prüfen. Host, Port, Datenbank und Benutzer mit den vorgesehenen Diensten vergleichen. Im Ziel müssen `users` und `orders` leer und `voenix` abwesend sein. Bei jeder Unklarheit abbrechen.

    ```shell
    psql -X -v ON_ERROR_STOP=1 "$ALTE_DATABASE_URL" -c '\conninfo' \
      -c 'SELECT max(version) FROM voenix.schema_migrations'
    psql -X -v ON_ERROR_STOP=1 "$NEUE_DATABASE_URL" -c '\conninfo' \
      -c "SELECT to_regnamespace('voenix'), (SELECT count(*) FROM public.users), (SELECT count(*) FROM public.orders)"
    ```

    Im geschützten Arbeitsverzeichnis einen SQL-Dump erstellen und einspielen. Bei vorhandener SQL-Datei nur den `psql`-Befehl ausführen. Bei einem Fehler nicht fortfahren.

    ```shell
    umask 077
    pg_dump --schema=voenix --no-owner --no-privileges "$ALTE_DATABASE_URL" \
      --file=voenix.sql && \
    psql -X -v ON_ERROR_STOP=1 --single-transaction "$NEUE_DATABASE_URL" -f voenix.sql
    ```

    Liegt das Schema wie bei der [V49-Probe](parity-fahrplan.md#nachtrag-zur-datenkopie) als PostgreSQL-Archiv aus `pg_dump -Fc --schema=voenix` vor, den SQL-Block überspringen und das Archiv einmalig einspielen.

    ```shell
    pg_restore --single-transaction --exit-on-error --no-owner --no-privileges \
      --dbname="$NEUE_DATABASE_URL" voenix-production.dump
    ```

    Im eingespielten Schema vor dem Import die TypeScript-Migrationsreihe und den höchsten Stand prüfen.

    ```shell
    psql -X -v ON_ERROR_STOP=1 "$NEUE_DATABASE_URL" \
      -c 'SELECT version, name, checksum FROM voenix.schema_migrations ORDER BY version DESC LIMIT 1'
    ```

4. **Importieren.** Zuerst im Ziel [Verluste zählen](#verluste-vor-dem-import-zählen). Dann in einer Shell der neuen App (`sliplane ssh <app>`) den Zielservice noch einmal prüfen und den Import bestätigen.

    ```shell
    ./voenix-shop legacy:import
    ```

    Bei vorhandenen Produktionszielen fragt der Befehl nach `PRODUCTION_SECRETS_KEY` der alten App. Damit öffnet er SFTP-Passwörter und SPOD-Tokens und verschlüsselt sie mit dem neuen `APP_KEY`. Jede ausgegebene Tabellenzahl ist mit der Quelle abgeglichen. Der Import bricht etwa bei Bestellpositionen ohne Druckbild, ungültigen Ländercodes, Rabatten oder Aktionszeiträumen, zu langen Telefonnummern, Einlösungen gelöschter Kunden und abgelehnten Login-Adressen ab. Fehler an der Ursache beheben und mit neuer Kopie beginnen. Bei einer Warnung über bezahlte Bestellungen ohne `ORDER_PAID` vor der Freigabe den Zahlungszeitpunkt klären. Ohne ihn fehlt die Rechnung.

5. **Dateien kopieren.** Vor dem Packen die drei Speicherpfade in der alten App prüfen. Die [V49-Kopie](parity-fahrplan.md#dateiabgleich-mit-der-v49-kopie) verwendet andere Pfade als die Standardkonfiguration. Dort ist `production/artifacts` leer, obwohl drei PDFs direkt unter `production/<job-id>/` liegen. Ausschlaggebend sind die Konfiguration und die referenzierten Dateien.

    | Einstellung | V49-Kopie unter `/app/data` | TypeScript-Standard unter `/app/data` |
    |---|---|---|
    | `IMAGE_PUBLIC_ROOT` | `public/images` | `images/public` |
    | `IMAGE_PRIVATE_ROOT` | `private/images` | `images/private` |
    | `PRODUCTION_ARTIFACT_ROOT` | `production` | `production/artifacts` |

    Das alte Volume in einem Wartungscontainer schreibgeschützt unter `/app/data` einhängen. Die folgenden drei Variablen für den ermittelten Stand setzen. Nur die acht benötigten Ordner packen. Den übrigen Bestand in der Sicherung behalten. Die neue App erzeugt den Bild-Cache selbst.

    ```shell
    set -e
    umask 077
    cd /app/data
    pub=public/images
    priv=private/images
    pdf=production
    set -- "$pub/articles/subcategory-example-images" "$pub/articles/mugs/variant-example-images" \
      "$pub/articles/spod/listing-images" "$pub/articles/spod/mockups" "$pub/articles/spod/size-charts" \
      "$pub/prompt-example-images" "$priv/print-images" "$pdf"
    tar -czf /tmp/voenix-data.tgz "$@"
    sha256sum /tmp/voenix-data.tgz
    find "$@" -type f | wc -l
    wormhole send --no-qr /tmp/voenix-data.tgz
    ```

    Anzahl und Prüfsumme getrennt festhalten. `wormhole` überträgt das Archiv Ende-zu-Ende-verschlüsselt über einen öffentlichen Relay-Server. Den Empfangscode nur in der Ziel-Shell verwenden. Den alten Shop ausgeschaltet lassen.

    In einer Shell der **neuen** App (`sliplane ssh <app>`) empfangen, entpacken und in die neuen Ordner verteilen. Ins Volume, nicht nach `/tmp`, weil das Archiv groß sein kann; als Nutzer `app`, deshalb gehören die Dateien gleich dem Container:

    ```shell
    set -e
    umask 077
    mkdir /app/storage/app/legacy
    cd /app/storage/app/legacy
    wormhole receive --noconfirm <code>
    sha256sum voenix-data.tgz
    ```

    Nur bei gleicher Prüfsumme entpacken. Dieselben drei Werte wie beim Packen einsetzen. Das Ziel ist ein frisches Volume mit leeren Bild- und Dokumentordnern.

    ```shell
    tar -xzf voenix-data.tgz
    pub=public/images
    priv=private/images
    pdf=production
    while read -r alt neu; do
      test -d "$alt" || { echo "Quellordner fehlt: $alt"; exit 1; }
      mkdir -p "../$neu"
      cp -a "$alt/." "../$neu/"
      printf '%s  %s -> %s\n' "$neu" "$(find "$alt" -type f | wc -l)" "$(find "../$neu" -type f | wc -l)"
      diff -qr "$alt" "../$neu"
    done <<EOF
    $pub/articles/subcategory-example-images public/article-subcategory-example-images
    $pub/articles/mugs/variant-example-images public/mug-variant-example-images
    $pub/articles/spod/listing-images public/spod-listing-images
    $pub/articles/spod/mockups public/spod-mockups
    $pub/articles/spod/size-charts public/spod-size-charts
    $pub/prompt-example-images public/prompt-example-images
    $priv/print-images private/print-images
    $pdf private/production-artifacts
    EOF
    find "$pub" "$priv" "$pdf" -type f | wc -l
    cd .. && find public/article-subcategory-example-images public/mug-variant-example-images public/spod-listing-images public/spod-mockups public/spod-size-charts public/prompt-example-images private/print-images private/production-artifacts -type f | wc -l
    ```

    Alle drei Gesamtzahlen müssen übereinstimmen. `diff` darf keine Unterschiede melden. Zusätzlich alle in der Datenbank referenzierten Pfade auf Existenz und die SHA-256-Prüfsummen der Produktions-PDFs gegen `production_jobs.content_sha256` prüfen. Ein bytegleicher Transfer kann Lücken aus der Quelle enthalten. Fehlende Originale und zusätzliche Dateien getrennt ausweisen. Nach der Abnahme temporäre Kopien und Transferarchive in beiden Containern entfernen.

6. **Webhooks und Domain übernehmen:** `MOLLIE_WEBHOOK_SECRET` und `PRODUCTION_SPOD_WEBHOOK_SECRET` mit denselben Werten wie in der alten App setzen und die Domain der alten App auf die neue umziehen. Die Pfade sind gleich, also bleiben offene Mollie-Zahlungen und die SPOD-Abos gültig.
7. **Worker und Scheduler der neuen App starten** und prüfen: Ein bestehender Kunde meldet sich mit seinem bisherigen Passwort an und sieht seine Bestellungen samt Bildern; der Admin zeigt dieselben Bestellungen.
8. **Mit einem Browser prüfen, der den alten Shop schon geladen hatte.** Die alte App hat in jedem Browser einen Service Worker hinterlassen, der Seiten aus seinem Cache liefert. Die neue App ersetzt ihn unter `/sw.js` durch einen, der sich abmeldet, alle Caches löscht und die offenen Tabs neu lädt. Nach dem ersten Aufruf, spätestens nach einem Neuladen, muss der neue Shop erscheinen, und in den Entwicklertools unter „Application → Service Workers" steht kein Worker mehr.

### Rückschaltung

**Vor der ersten Änderung im importierten Shop** hält der Betreiber den öffentlichen Zugriff und die Webhooks in Wartung. Beide Hintergrunddienste des Ziels bleiben aus. Bei der Probe für das Ziel nur lesende Abrufe wie `GET /api/ready` und `GET /api/countries` zulassen. Auch die Bestellbestätigung kann eine Zahlung abfragen.

1. Ziel vom Proxy trennen und anhalten. Prüfen, dass weder Schreibzugriffe noch externe Aufträge erfolgt sind. Im Zweifel den Abgleich unten durchführen.
2. Ursprüngliches Image mit unveränderter Datenbank, Volume und Konfiguration starten. Die TypeScript-App startet im Normalbetrieb ihre Worker selbst. Für die isolierte Probe nur den HTTP-Dienst starten.
3. Domain und beide Webhook-Pfade auf die Quelle zurücksetzen. Bereitschaft, Länderliste und bestehende Sitzung prüfen. Erst dann Wartung aufheben und im Wartungsfenster eingegangene Zahlungen und Produktionsmeldungen prüfen.

**Nach einer Änderung oder externen Auslösung** stoppt der Betreiber zuerst die Verarbeitung auf beiden Seiten, sichert beide Datenstände samt Dateien und hält Beginn und Ende des betroffenen Zeitraums fest. Keine erneute Einspielung über das beschriebene Ziel. Die folgenden Rollen sind vor dem Fenster namentlich zu besetzen.

| Zuständig | Abgleich vor Wiederaufnahme |
| --- | --- |
| Entwicklung | Bestellungen, Positionen, Beträge, Statusverlauf und Stornierungen je Bestellnummer gegenüberstellen. Fehlende oder widersprüchliche Vorgänge einzeln festhalten. |
| Betreiber und Entwicklung | Für jede Mollie-ID Zahlung, Betrag, Rückerstattung und Rückbuchung mit dem Anbieter abgleichen. Mollie- und SPOD-Webhooks anhand der Anbieterreferenz und des bereits verbuchten Ereignisses zuordnen. Nur nachweislich fehlende Änderungen nachtragen. |
| Betreiber mit Lieferanten | Pro Bestellung, Lieferant und Job den Eingang über SFTP-Dateiname und Prüfsumme bzw. SPOD-Referenz bestätigen. Stopp, Versand und Tracking prüfen. Bei unklarer Annahme keine erneute Übermittlung. |
| Betreiber | Nach dokumentierter Klärung genau einen führenden Stand freigeben, Domain und Webhooks dorthin routen und nur dessen Verarbeitung starten. |

### Was nicht mitkommt

- **Sitzungen:** Alle Kunden und Admins sind abgemeldet. Das bisherige Passwort gilt weiter und wird bei der ersten Anmeldung auf bcrypt umgestellt; nur ein Passwort über 72 Bytes muss über „Passwort vergessen“ neu gesetzt werden.
- **Gäste:** Der Gast-Cookie der neuen App ist ein anderer. Gast-Warenkörbe und Magic Coins von Gästen sind nicht mehr zuzuordnen; Gast-Bestellungen bleiben über den Link aus der Bestellmail erreichbar.
- **Queue:** Jobs der neuen App aus der Zeit vor dem Import werden verworfen.
- **Links und Tokens:** offene Bestätigungs-, Reset- und E-Mail-Änderungslinks sowie die Access-Tokens für MCP. Tokens im Admin neu ausstellen.
- **Warenkorbposten ohne Druckbild**, die das neue Schema nicht zulässt, und Betriebsbefunde zu Mails der alten Queue.

### Vorbereitung für Support und MCP

Vor dem Fenster je aktivem MCP-Client den zuständigen Admin, den Namen und den sicheren Übergabeweg festlegen. Erst nach dem letzten Import und der Entscheidung für das Ziel unter `/admin/access-tokens` je Client ein neues Token erzeugen. Das einmal angezeigte Token direkt im Secret-Speicher des Clients hinterlegen, mit `tools/list` an `POST /api/mcp` prüfen und Test-Tokens widerrufen. Den separaten SPOD-Client behandelt [Paket 3](parity-fahrplan.md#paket-3--kompatibilität-nach-tatsächlicher-nutzung).

**Hinweis vor dem Wechsel**

> Wenn du als Gast einkaufst, schließe deinen Einkauf bitte vor der Wartung ab. Dein Gast-Warenkorb und deine übrigen Gast-Coins sind danach nicht mehr verfügbar. Bewahre die Bestellmail auf. Über den Link darin erreichst du deine Bestellung weiterhin.

**Hinweis nach dem Wechsel**

> Bitte melde dich erneut an. Falls dein bisheriges Passwort länger als 72 Bytes ist, setze es über „Passwort vergessen“ neu. Umlaute und Sonderzeichen können mehrere Bytes belegen. Fordere offene Bestätigungs- oder Passwortlinks erneut an. Einen noch nicht bestätigten Wechsel deiner E-Mail-Adresse kannst du im Profil erneut starten.

### Cookies und Datenschutztext

Die neue App setzt andere Cookies als die alte (`voenix.auth`, `XSRF-TOKEN`, `voenix.guest`). Die Cookie-Liste bei iubenda muss deshalb vor dem Umschalten auf diese drei umgestellt werden; alle sind technisch notwendig:

| Cookie | Zweck | Wer bekommt ihn | Laufzeit |
| --- | --- | --- | --- |
| `voenix_shop_session` | Sitzung: Anmeldung, Formularfehler, Hinweise. Enthält nur die Sitzungs-ID; die Daten liegen in der Datenbank. `HttpOnly`, `SameSite=Lax`, über HTTPS `Secure`. | jeder Besucher einer Seite | bis der Browser schließt (`SESSION_EXPIRE_ON_CLOSE`), höchstens `SESSION_LIFETIME`, also 24 h seit dem letzten Aufruf |
| `XSRF-TOKEN` | Schutz vor gefälschten Anfragen (CSRF). Der Browser-Code liest ihn und schickt ihn bei jeder Änderung mit, deshalb ohne `HttpOnly`. | jeder Besucher einer Seite | wie die Sitzung |
| `voenix_guest` | Ordnet Gästen ohne Konto Warenkorb, Magic Coins und Bestellungen zu. Verschlüsselt. | Gäste, erst beim ersten Bild oder Warenkorb-Eintrag | 30 Tage |

Der Name der Sitzung folgt aus `APP_NAME` (`Voenix Shop`). Die Datenschutzseite des Shops liest den Text bei iubenda und hält ihn eine Stunde frisch; danach holt sie ihn beim nächsten Aufruf im Hintergrund neu. Nur wenn iubenda nicht antwortet, zeigt sie den alten Text bis zu 30 Tage weiter.

## Domain, HTTPS und Auto-Deploy

HTTPS kommt automatisch von Sliplane, sowohl für `*.sliplane.app` als auch für eigene Domains.

1. Service → **Domains** → **Add Domain** → z. B. `shop.example.com` eintragen.
2. Beim DNS-Anbieter den angezeigten Eintrag setzen: `CNAME` auf `<service>.sliplane.app` für Subdomains, `ANAME`/`ALIAS` oder `A`/`AAAA` mit den angezeigten IPs für die Root-Domain.
3. `APP_URL=https://shop.example.com` setzen und **Save and redeploy**. Danach antwortet die App nur noch unter der eigenen Domain; die `*.sliplane.app`-Adresse liefert `400`.

Auto-Deploy ist standardmäßig an: jeder Push auf `main` baut und deployt neu. Damit nicht jede README-Änderung einen Rust-Build auslöst, in den Service-Settings unter **Ignore Paths** z. B. `**/*.md` und `tests/**` eintragen.

Achtung: Auto-Deploy wartet nicht auf die CI – ein Push mit roten Tests landet trotzdem in Produktion. Wer das vermeiden will, schaltet Auto-Deploy aus und ruft am Ende des CI-Workflows den Deploy-Hook (GET-URL aus den Service-Settings, als GitHub-Secret) auf.

## Checkliste und Troubleshooting

### Nach dem ersten Deploy prüfen

- [ ] `https://<domain>/up` liefert `200`.
- [ ] Startseite und Admin-Login laden, CSS und JS kommen mit (`/build/...` ohne 404).
- [ ] Logs zeigen die gelaufenen Migrationen und keinen Fehler: `sliplane logs <service>`.
- [ ] Ein Beispielbild hochladen, redeployen – das Bild ist unter `/storage/...` noch da (Volume greift).
- [ ] App, Worker und Scheduler zeigen dasselbe Volume an `/app/storage/app`: `sliplane ssh <service>` und `ls /app/storage/app` listet in allen dreien `public` und `private`.
- [ ] Admin-Passwort geändert, falls der Seeder gelaufen ist.
- [ ] `APP_DEBUG=false` gesetzt.
- [ ] Worker läuft: einen SPOD-Katalog-Sync starten, `sliplane logs <worker>` zeigt den Job.
- [ ] Scheduler läuft: `sliplane logs <scheduler>` zeigt die Aufgaben `operations`, `production`, `outbox` und `spod-stock`.
- [ ] Die App-Logs zeigen beim Start `startup configuration` mit `mollie_mode="live"` und keine Warnung.
- [ ] `docker inspect` bzw. das Sliplane-Dashboard zeigt den App-Container als `healthy`.
- [ ] Eine Testbestellung mit `MOLLIE_API_KEY=test_...` kommt nach der Zahlung als „Bezahlt“ zurück, und die Bestellbestätigung landet im Postfach.

### Häufige Fehler

| Symptom | Ursache und Lösung |
| --- | --- |
| Build bricht mit „Killed“ oder OOM ab | Rust-Release-Build braucht zu viel RAM. Server vergrößern – oder das Image in GitHub Actions bauen, in eine Registry pushen und in Sliplane als Image-Service deployen. |
| Deploy hängt, Health check schlägt fehl | App lauscht nicht auf `0.0.0.0` oder `PORT`/`SERVER_PORT` stimmen nicht überein. Startet die App länger als 60 s (z. B. lange Migration), `SLIPLANE_GRACE_PERIOD` erhöhen. |
| Container startet neu, Log zeigt Migrationsfehler | `DATABASE_URL` falsch oder DB nicht erreichbar. Bei Managed PostgreSQL die Zugriffsliste prüfen. |
| Jede Seite liefert `400 Bad Request` | Host passt nicht zu `APP_URL`, z. B. nach Domainwechsel ohne Redeploy. |
| Links und Redirects zeigen auf `http://` | `trust_proxies` fehlt in `src/app.rs`. |
| Seite ohne Styles | `public/build` fehlt im Image – Assets-Stufe im Dockerfile prüfen. |
| Hochgeladene Bilder oder Druckbilder nach Deploy weg | Volume nicht oder am falschen Pfad gemountet; richtig ist `/app/storage/app`, in App, Worker und Scheduler. |
| Produktion meldet fehlende Druckbilder | Der Scheduler hängt nicht am Volume der App oder an einem anderen Pfad. |
| Bild-Generierung, Hintergrundentfernung oder SPOD-Aufrufe im Admin brechen ab, bevor die App aufgibt | Diese Routen warten bis 255 s (`src/routes/web.rs`), alle übrigen 30 s. Ob der Sliplane-Proxy früher abbricht, dokumentiert Sliplane nicht und ist nicht gemessen. |
| Jeder Deploy dauert lange | Erwartbar: ohne Build-Cache kompiliert Sliplane alle Crates neu. Mit Ignore Paths unnötige Builds vermeiden. |

### Quellen

- `deployment.md`, `filesystem.md`, `middleware.md`, `scheduling.md`, `seeding.md` aus `laravel-rust` 0.7.0 (`node .agents/skills/writing-laravel-rust-apps/scripts/docs-path.mjs` zeigt den lokalen Pfad)
- [Sliplane: Deploying a service](https://docs.sliplane.io/services/deploying-a-service)
- [Sliplane: Service settings](https://docs.sliplane.io/services/service-settings)
- [Sliplane: Volumes](https://docs.sliplane.io/servers/volumes)
- [Sliplane: Databases](https://docs.sliplane.io/databases/getting-started)
- [Sliplane: Custom domains](https://docs.sliplane.io/services/custom-domains)
