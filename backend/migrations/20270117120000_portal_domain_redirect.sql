-- L'adresse habituelle d'un portail mène à son domaine (ADR 0028), sauf si on le refuse. `seen_at` : première visite
-- arrivée par le domaine. Avant, le DNS ou le proxy inverse n'est peut-être pas prêt : y mener couperait le portail.
ALTER TABLE portals ADD COLUMN domain_redirect BOOLEAN NOT NULL DEFAULT TRUE;
ALTER TABLE portal_domains ADD COLUMN seen_at TIMESTAMPTZ;
