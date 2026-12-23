-- Vérification des mises à jour, réglée dans l'administration : NULL = personne n'a encore choisi (la question est posée
-- aux administrateurs). `update_notified` : dernière version annoncée, pour n'écrire qu'une fois par version.
ALTER TABLE global_settings
    ADD COLUMN update_check BOOLEAN,
    ADD COLUMN update_notified TEXT;
