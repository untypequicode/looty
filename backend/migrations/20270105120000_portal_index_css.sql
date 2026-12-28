-- Portails (ADR 0028, #618) : référencement choisi par portail, et feuille de style libre si l'instance l'admet.
ALTER TABLE portals ADD COLUMN indexed BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE global_settings ADD COLUMN IF NOT EXISTS portals_custom_css BOOLEAN NOT NULL DEFAULT FALSE;
