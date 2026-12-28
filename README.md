# Pantry (ash-sandbox)

A small food-item API, written in Rust with [Axum](https://github.com/tokio-rs/axum) and Postgres. It exists so that [Ash](https://github.com/steview/ash) has a safe project to practise on: Ash works through a tree of tickets here, then everything is reset to the `baseline` tag and run again.

Expect this repository's `main` branch, branches, pull requests and issues to be reset often.

## Running it

```sh
docker compose up -d                 # Postgres on localhost:5432
export DATABASE_URL=postgres://pantry:pantry@localhost:5432/pantry
cargo run                            # serves on http://localhost:3000
```

## Checking it

`bin/check` runs formatting, Clippy (warnings are errors) and every test. The integration tests create a throwaway database per test, so `DATABASE_URL` needs a user allowed to create databases.

## API

| Method | Path | Does |
|---|---|---|
| `GET` | `/health` | Returns `ok` |
| `GET` | `/items` | Lists items, sorted by name |
| `GET` | `/items/{id}` | One item, or 404 |
| `POST` | `/items` | Creates an item from `{ "name": "...", "brand": "..." }` (brand optional). Names are trimmed and must be 1 to 200 characters. Returns 201, or 422 with `{ "error": "..." }` |

Nutrition facts (energy, protein, fat and carbohydrate per item) are stored in the `item_nutrients` table but not yet exposed by the API.
