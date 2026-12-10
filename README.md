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

## Prüfen

```shell
cargo test
cargo clippy --all-targets
npm run types:check
npm run check
```

## Betrieb

Deployment, Umgebungsvariablen und Container: `docs/deployment.md`.
