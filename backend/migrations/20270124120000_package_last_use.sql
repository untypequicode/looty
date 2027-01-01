-- Dernière compilation qui a lu chaque paquet ajouté à l'instance. Le défaut date aussi les paquets déjà là : on ne sait
-- pas quand ils ont servi, ils ne doivent pas passer pour inutilisés dès la mise à jour.
ALTER TABLE latex_packages ADD COLUMN last_used_at TIMESTAMPTZ NOT NULL DEFAULT NOW();
ALTER TABLE typst_packages ADD COLUMN last_used_at TIMESTAMPTZ NOT NULL DEFAULT NOW();
