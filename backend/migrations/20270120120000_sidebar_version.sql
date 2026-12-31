-- Les comptes déjà présents gardent leur barre latérale : seuls ceux créés après cette mise à jour
-- commencent sur la nouvelle. `sidebarV` absent = nouvelle barre ; la personne peut en changer.
UPDATE users SET prefs = prefs || '{"sidebarV": 1}'::jsonb;
