# Voenix Shop

Der Voenix-Shop: Fotos, von KI neu interpretiert und auf Tassen und T-Shirts gedruckt. Laravel for Rust mit Inertia, Vue, TypeScript und Tailwind; Aufbau und Konventionen stehen in `AGENTS.md`.

## Lokal starten

```shell
cp .env.example .env
cargo run -- key:generate
cargo run -- migrate
npm install
npm run dev
cargo run
```

`npm run dev` startet Server, Queue-Worker, Scheduler und Vite. Der Scheduler führt jede Minute auch Produktion und Mail-Outbox aus. In die lokale `.env` und Datenbank gehören deshalb nur Testzugänge für Mollie, SPOD, SFTP und Mail, sonst gehen echte Aufträge oder Mails raus. Ohne Scheduler: `npm run dev:server`, `npm run dev:queue` und `npm run dev:vite` einzeln starten.

Wird der Scheduler mitten in einer Aufgabe hart beendet, bleibt deren Sperre bis zu zwei Stunden liegen. `cargo run -- schedule:clear-cache` löst sie; vorher `npm run dev` beenden.

## Prüfen

```shell
cargo test
cargo clippy --all-targets
npm run types:check
npm run check
```

## Betrieb

Deployment, Umgebungsvariablen und Container: `docs/deployment.md`.
