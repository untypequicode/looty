-- Aperçu de la première diapositive (SVG produit par l'interface, affiché seulement en <img>) :
-- listes de pages et résultats de recherche, comme l'aperçu des canevas.
ALTER TABLE pages_all ADD COLUMN IF NOT EXISTS slides_preview TEXT;
ALTER TABLE pages_all ADD COLUMN IF NOT EXISTS slides_preview_at TIMESTAMPTZ;
CREATE OR REPLACE VIEW pages AS SELECT * FROM pages_all WHERE deleted_at IS NULL;
