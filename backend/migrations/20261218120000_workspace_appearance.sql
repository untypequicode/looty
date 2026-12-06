-- Apparence d'un espace, choisie par ses administrateurs : identifiant de thème et couleur
-- d'accent (voir backend/src/theme.rs). NULL : valeurs par défaut de l'instance.
ALTER TABLE workspaces ADD COLUMN IF NOT EXISTS theme TEXT;
ALTER TABLE workspaces ADD COLUMN IF NOT EXISTS accent TEXT;
