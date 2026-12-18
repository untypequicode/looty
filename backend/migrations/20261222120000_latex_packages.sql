-- Paquets LaTeX de l'instance (ADR 0025) : paquets TeX Live ajoutés à uploads/latex/texmf depuis un projet.
CREATE TABLE IF NOT EXISTS latex_packages (
    name TEXT PRIMARY KEY,
    installed_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    installed_by UUID REFERENCES users(id) ON DELETE SET NULL,
    project_id UUID REFERENCES projects(id) ON DELETE SET NULL
);
-- Interrupteur de l'administration (activé par défaut).
ALTER TABLE global_settings ADD COLUMN IF NOT EXISTS latex_install_enabled BOOLEAN NOT NULL DEFAULT TRUE;
