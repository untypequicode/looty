-- Carte « Bien démarrer » : montrée aux personnes qui arrivent dans un espace à partir de maintenant.
-- Le défaut ne touche pas les membres déjà là ; la carte s'efface une fois ses actions faites ou masquée.
ALTER TABLE workspace_members ALTER COLUMN prefs SET DEFAULT '{"welcome": true}'::jsonb;
