CREATE TABLE items (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 200),
    brand TEXT CHECK (brand IS NULL OR char_length(brand) BETWEEN 1 AND 200),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX items_name_idx ON items (lower(name));
