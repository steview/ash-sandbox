CREATE TABLE item_servings (
    id UUID PRIMARY KEY,
    item_id UUID NOT NULL REFERENCES items (id) ON DELETE CASCADE,
    label TEXT NOT NULL CHECK (char_length(label) BETWEEN 1 AND 50),
    grams NUMERIC(7,2) NOT NULL CHECK (grams > 0),
    UNIQUE (item_id, label)
);
