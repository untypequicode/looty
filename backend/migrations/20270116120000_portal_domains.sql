-- Nom de domaine d'un portail (ADR 0028), attribué par un administrateur de l'instance. Un domaine retiré, ou dont le
-- portail a été supprimé, reste ici sans portail : tant que son DNS mène à Looty, il ne doit rien montrer d'autre.
CREATE TABLE portal_domains (
    domain TEXT PRIMARY KEY,
    portal_id UUID UNIQUE REFERENCES portals(page_id) ON DELETE SET NULL,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
