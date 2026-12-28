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
| `POST` | `/items/{id}/servings` | Adds a serving size from `{ "label": "1 slice", "grams": 30 }`. Labels are trimmed, must be 1 to 50 characters and are unique per item (case-sensitive). Grams must be 0.01 to 99999.99 and are rounded to two decimals. Returns 201, 404 for an unknown item, or 422 with `{ "error": "..." }` |
| `GET` | `/items/{id}/servings` | Lists an item's serving sizes, by grams then label, or 404 |
