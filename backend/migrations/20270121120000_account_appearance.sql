-- Thème et couleur choisis pour tous ses espaces. `users.theme` existe déjà : c'est le mode clair ou sombre.
ALTER TABLE users ADD COLUMN look TEXT, ADD COLUMN accent TEXT;
