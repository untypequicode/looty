-- Portails (ADR 0028, #618) : commentaires affichés après validation, et contributions (message, fichier) déposées sans
-- compte. Les deux sont désactivés d'origine.
ALTER TABLE portals ADD COLUMN comments BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE portals ADD COLUMN contributions BOOLEAN NOT NULL DEFAULT FALSE;

-- Un fichier déposé par un visiteur compte dans la place du portail, mais n'en fait pas partie tant qu'il n'est pas accepté.
ALTER TABLE portal_files DROP CONSTRAINT IF EXISTS portal_files_role_check;
ALTER TABLE portal_files ADD CONSTRAINT portal_files_role_check CHECK (role IN ('file', 'logo', 'contribution'));

CREATE TABLE portal_messages (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    portal_id UUID NOT NULL REFERENCES portals(page_id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('comment', 'contribution')),
    -- Document commenté (clé publique, stable d'une version à l'autre).
    key TEXT,
    -- Nom donné par le visiteur, jamais vérifié ; rien d'autre n'est gardé de lui.
    author TEXT NOT NULL DEFAULT '',
    body TEXT NOT NULL DEFAULT '',
    file_id UUID REFERENCES portal_files(id) ON DELETE SET NULL,
    -- Commentaire visible des visiteurs.
    approved_at TIMESTAMPTZ,
    approved_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK ((kind = 'comment') = (key IS NOT NULL))
);
CREATE INDEX idx_portal_messages ON portal_messages(portal_id, kind, key, created_at);
