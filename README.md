<!-- AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student -->

# WattWatch

A home energy monitor. A Rust backend reads power and room readings (from a
Raspberry Pi PiHat, or replayed from JSON fixtures during development), stores
them in SQLite and serves them over HTTP and a WebSocket. An Expo / React Native
app shows the readings live, plus energy use, costs, grid carbon and alerts.

| Folder      | What it holds                                                    |
|-------------|------------------------------------------------------------------|
| `backend/`  | Rust server (axum, sqlx, SQLite) and its `config.toml`           |
| `app/`      | Expo app (Android, iOS and web)                                  |
| `fixtures/` | Fake data scenarios the backend replays (`typical-day`, `alert-demo`) |

## Screens

- **Dashboard**: live power, current and room climate
- **Power**: power and current charts
- **Energy and cost**: daily kWh and cost, using the Octopus Energy tariff or a manual rate
- **Grid carbon**: UK Carbon Intensity for your region
- **Environment**: temperature, humidity and dew point
- **Alerts** and **Alert rules**: live alerts and their thresholds
- From the account menu: tariff, invites, account and password, and system status

There are two roles. **Admins** change settings and invite people.
**Viewers** can only look; invite codes always create viewers.

## Quick start with Docker

```sh
docker compose up --build
```

- App: <http://localhost:8081>
- Backend: <http://localhost:8080>
- Sign in as `admin` with password `12345678900987654321`

On the first start the backend creates this admin account and fills in
12 months of demo history, which takes a minute or so. The data is kept in
the `wattwatch-data` volume; `docker compose down -v` deletes it, and the next
start seeds it again. To change the admin account or how many months are
seeded, edit `ADMIN_USERNAME`, `ADMIN_PASSWORD` and `SEED_MONTHS` in
`docker-compose.yml` (`SEED_MONTHS: 0` turns seeding off).

**On a phone with Expo Go:** put this computer's Wi-Fi address in `.env`
(`HOST_IP=192.168.0.40`; find it with `hostname -I`). Then run
`docker compose up` (`.env` turns on the `mobile` profile) and scan the QR code that appears in the log.
You can also see the code with `docker compose logs expo`. The phone must
be on the same Wi-Fi, and ports 8080 and 8082 must be open in the firewall.

## Running without Docker

You need Rust (1.85 or newer) and Node.js 20 or newer.

**Backend**

```sh
cd backend
cargo run                                  # serves on http://localhost:8080
```

On its first start, the server prints a one-time **setup code**. Enter it in
the app's Register screen to create the admin account. If you'd rather create
accounts from the command line:

```sh
WATTWATCH_PASSWORD='at least 12 characters' cargo run -- create-user --username admin --role admin
cargo run -- seed-history --months 12      # demo history for the charts
```

**App**

```sh
cd app
npm install
npx expo start --web                       # web on http://localhost:8081
npx expo start                             # or scan the QR code with Expo Go
```

The app connects to `http://localhost:8080` by default. You can change it on
the sign-in screen, for example to `192.168.1.20` when using a phone. You
can also set it in `app/.env.local` with `EXPO_PUBLIC_API_URL`.

## Configuration

The backend reads `backend/config.toml`. Every value can be overridden with an
environment variable: use `WATTWATCH__` plus the section and key, separated by
double underscores. For example, `WATTWATCH__SERVER__BIND=0.0.0.0:9000`.
The settings you will most likely change are:

- `server.cors_origins`: browser origins allowed to call the API
- `source.scenario`: which fixture is replayed
- `database.retention_days`: how long raw readings are kept; hourly and daily totals are kept for good
- `tariff.*` and `carbon.postcode`: defaults for costs and carbon (admins can change them in the app)

## Checks

```sh
cd backend && cargo test && cargo clippy
cd app && npm run lint && npm run typecheck
```
