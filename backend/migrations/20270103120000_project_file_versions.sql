-- Fichier d'un projet tel qu'il était avant qu'un client MCP le remplace ou le supprime (ADR 0027, #620). Gardé 30 jours.
CREATE TABLE project_file_versions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    project_id UUID NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    content TEXT NOT NULL,
    -- Nom du client, gardé après la fin de son jeton.
    via TEXT NOT NULL,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_project_file_versions ON project_file_versions(project_id, created_at DESC);
