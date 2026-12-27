-- Portails, suite (ADR 0028) : date de fin (#610), compteurs de visites (#611), copie gardée par le visiteur (#612).

-- Passé ce moment, le portail ne répond plus. Vérifié à chaque requête : aucune tâche ne le ferme.
ALTER TABLE portals ADD COLUMN closes_at TIMESTAMPTZ;
-- Les visiteurs peuvent télécharger le portail et le garder hors ligne.
ALTER TABLE portals ADD COLUMN copies BOOLEAN NOT NULL DEFAULT FALSE;

-- La seule définition de « ouvert aux visiteurs » (l'accès, lui, est vérifié par `site::admit`).
CREATE FUNCTION portal_open(r portals) RETURNS BOOLEAN AS $$
    SELECT r.online AND (r.closes_at IS NULL OR r.closes_at > NOW());
$$ LANGUAGE sql STABLE;

-- Un compteur par jour et par document (`key` vide : arrivées sur le portail). Rien sur les visiteurs.
CREATE TABLE portal_visits (
    portal_id UUID NOT NULL REFERENCES portals(page_id) ON DELETE CASCADE,
    day DATE NOT NULL DEFAULT CURRENT_DATE,
    key TEXT NOT NULL DEFAULT '',
    count BIGINT NOT NULL DEFAULT 1,
    PRIMARY KEY (portal_id, day, key)
);
