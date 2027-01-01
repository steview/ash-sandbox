CREATE TABLE item_nutrients (
    item_id UUID PRIMARY KEY REFERENCES items (id) ON DELETE CASCADE,
    energy_kcal NUMERIC(7, 2) NOT NULL CHECK (energy_kcal >= 0),
    protein_g NUMERIC(7, 2) NOT NULL CHECK (protein_g >= 0),
    fat_g NUMERIC(7, 2) NOT NULL CHECK (fat_g >= 0),
    carbohydrate_g NUMERIC(7, 2) NOT NULL CHECK (carbohydrate_g >= 0)
);
