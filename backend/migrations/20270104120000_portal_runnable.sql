-- Notebook d'un portail que le visiteur peut exécuter dans son navigateur (ADR 0028, #614). Les autres fichiers du
-- projet lui deviennent lisibles : le code en a besoin.
ALTER TABLE portal_nodes ADD COLUMN runnable BOOLEAN NOT NULL DEFAULT FALSE;
