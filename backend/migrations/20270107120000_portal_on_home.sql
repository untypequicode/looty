-- Portails : un élément peut rester hors de l'accueil en tuiles (ADR 0028). Par défaut, tout y est.
ALTER TABLE portal_nodes ADD COLUMN on_home BOOLEAN NOT NULL DEFAULT TRUE;
