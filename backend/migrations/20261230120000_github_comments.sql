-- Commentaires des issues repris dans l'activité des tâches (ADR 0026).
ALTER TABLE task_comments ADD COLUMN IF NOT EXISTS github_id BIGINT, ADD COLUMN IF NOT EXISTS github_login TEXT, ADD COLUMN IF NOT EXISTS github_url TEXT;
CREATE UNIQUE INDEX IF NOT EXISTS idx_task_comments_github ON task_comments(task_id, github_id) WHERE github_id IS NOT NULL;
-- Nombre annoncé par GitHub : s'il est inférieur à celui des commentaires repris, l'un d'eux a été supprimé.
ALTER TABLE github_issues ADD COLUMN IF NOT EXISTS comments BIGINT NOT NULL DEFAULT 0, ADD COLUMN IF NOT EXISTS comments_read BOOLEAN NOT NULL DEFAULT FALSE;
-- Commentaires modifiés depuis cette date à relire ; NULL : jamais relevés.
ALTER TABLE github_boards ADD COLUMN IF NOT EXISTS comments_until TIMESTAMPTZ;

-- Tableaux déjà reliés : tout relire une fois.
UPDATE github_boards SET synced_until = '2008-01-01', last_sync_at = NULL WHERE synced_until IS NOT NULL;
