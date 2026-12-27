-- Serveur MCP (ADR 0027). GLOSSARY : Client MCP, Jeton MCP, Accord d'écriture, Accord de publication.

-- Jeton MCP : une ligne `api_tokens` de portée `mcp`. Les éléments personnels gardés dans un espace partagé
-- restent hors de sa portée, sauf choix contraire à la création.
ALTER TABLE api_tokens ADD COLUMN IF NOT EXISTS include_personal BOOLEAN NOT NULL DEFAULT FALSE;

-- Interrupteur d'instance (Administration > Instance) : coupé, tous les appels sont refusés, les jetons restent.
ALTER TABLE global_settings ADD COLUMN IF NOT EXISTS mcp_enabled BOOLEAN NOT NULL DEFAULT TRUE;

-- Accords d'écriture : demandés par un client, donnés par la personne, pour un jeton ET un espace.
-- pending (demande) → active (jusqu'à expires_at) | refused ; active → stopped.
CREATE TABLE IF NOT EXISTS mcp_agreements (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    token_id UUID NOT NULL REFERENCES api_tokens(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    workspace_id UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    status VARCHAR(10) NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'active', 'refused', 'stopped')),
    requested_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    decided_at TIMESTAMPTZ,
    expires_at TIMESTAMPTZ
);
-- Une seule demande en attente par jeton et par espace.
CREATE UNIQUE INDEX IF NOT EXISTS idx_mcp_agreements_pending ON mcp_agreements(token_id, workspace_id) WHERE status = 'pending';
CREATE INDEX IF NOT EXISTS idx_mcp_agreements_user ON mcp_agreements(user_id, requested_at DESC);

-- Accords de publication : ce que le client propose de rendre visible hors de Looty. Looty garde le contenu et
-- écrit exactement celui-là. `kind` : `page_append` ; d'autres publications s'y ajouteront (portails, ADR 0028).
CREATE TABLE IF NOT EXISTS mcp_publications (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    token_id UUID NOT NULL REFERENCES api_tokens(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    workspace_id UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    kind VARCHAR(30) NOT NULL,
    target_id UUID NOT NULL,
    payload TEXT NOT NULL,
    status VARCHAR(10) NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'accepted', 'refused')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    decided_at TIMESTAMPTZ
);
CREATE INDEX IF NOT EXISTS idx_mcp_publications_user ON mcp_publications(user_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_mcp_publications_token ON mcp_publications(token_id) WHERE status = 'pending';

-- Signature « Ethan, via Claude » : le nom du jeton est recopié, il reste lisible après sa suppression.
ALTER TABLE page_activities ADD COLUMN IF NOT EXISTS via TEXT;
ALTER TABLE task_activities ADD COLUMN IF NOT EXISTS via TEXT;
ALTER TABLE page_revisions ADD COLUMN IF NOT EXISTS via TEXT;
ALTER TABLE workspace_events ADD COLUMN IF NOT EXISTS created_via TEXT;
