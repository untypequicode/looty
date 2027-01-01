-- Projets Typst et paquets Typst de l'instance (ADR 0036), rangés dans uploads/typst/packages.
ALTER TABLE projects DROP CONSTRAINT IF EXISTS projects_kind_check;
ALTER TABLE projects ADD CONSTRAINT projects_kind_check CHECK (kind IN ('site', 'latex', 'notebook', 'typst'));
CREATE TABLE IF NOT EXISTS typst_packages (
    name TEXT NOT NULL,
    version TEXT NOT NULL,
    installed_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    installed_by UUID REFERENCES users(id) ON DELETE SET NULL,
    project_id UUID REFERENCES projects(id) ON DELETE SET NULL,
    PRIMARY KEY (name, version)
);
ALTER TABLE global_settings ADD COLUMN IF NOT EXISTS typst_install_enabled BOOLEAN NOT NULL DEFAULT TRUE;
