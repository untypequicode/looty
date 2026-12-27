-- Portails (ADR 0028, #600) : un mini-site composé dans l'arbre de l'espace, dont les visiteurs ne lisent
-- qu'une copie figée. Un portail est une page (`default_view = 'portal'`) : ses pages propres sont rangées
-- sous elle, et droits, corbeille et historique sont ceux des pages.

DO $$
DECLARE c TEXT;
BEGIN
    FOR c IN SELECT conname FROM pg_constraint
             WHERE conrelid = 'pages_all'::regclass AND contype = 'c' AND pg_get_constraintdef(oid) LIKE '%default_view%'
    LOOP
        EXECUTE format('ALTER TABLE pages_all DROP CONSTRAINT %I', c);
    END LOOP;
END $$;
ALTER TABLE pages_all ADD CONSTRAINT pages_all_default_view_check CHECK (default_view IN ('doc', 'canvas', 'slides', 'portal'));

-- Place des portails de l'espace (fichiers et copies figées), distincte du quota du Drive.
ALTER TABLE workspaces ADD COLUMN IF NOT EXISTS portal_quota_mb INTEGER NOT NULL DEFAULT 1024;
-- Portails ouverts sans compte (lien secret, mot de passe) permis sur l'instance.
ALTER TABLE global_settings ADD COLUMN IF NOT EXISTS portals_without_account BOOLEAN NOT NULL DEFAULT TRUE;

CREATE TABLE portals (
    page_id UUID PRIMARY KEY REFERENCES pages_all(id) ON DELETE CASCADE,
    -- Code secret de l'adresse (`/p/<nom>-<code>`) : lui seul compte, le nom est décoratif.
    code TEXT NOT NULL UNIQUE,
    online BOOLEAN NOT NULL DEFAULT FALSE,
    -- Restauré de la corbeille : reste hors ligne tant qu'il n'est pas publié de nouveau.
    must_publish BOOLEAN NOT NULL DEFAULT FALSE,
    current_version UUID,
    access_mode TEXT NOT NULL DEFAULT 'link' CHECK (access_mode IN ('link', 'password', 'accounts')),
    password_hash TEXT,
    -- Augmente à chaque changement de mot de passe : les accès déjà donnés tombent.
    password_rev INTEGER NOT NULL DEFAULT 0,
    -- Mode « comptes » : toute l'instance, ou les personnes et groupes de `portal_access`.
    accounts_scope TEXT NOT NULL DEFAULT 'instance' CHECK (accounts_scope IN ('instance', 'chosen')),
    -- Apparence de travail ; la version publiée porte sa propre copie.
    appearance JSONB NOT NULL DEFAULT '{}',
    -- Augmente à chaque retrait : une publication préparée avant un retrait est refusée.
    withdraw_rev BIGINT NOT NULL DEFAULT 0,
    published_at TIMESTAMPTZ,
    published_by UUID REFERENCES users(id) ON DELETE SET NULL,
    cut_at TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE portal_access (
    portal_id UUID NOT NULL REFERENCES portals(page_id) ON DELETE CASCADE,
    user_id UUID REFERENCES users(id) ON DELETE CASCADE,
    group_id UUID REFERENCES instance_groups(id) ON DELETE CASCADE,
    CHECK ((user_id IS NULL) <> (group_id IS NULL)),
    UNIQUE (portal_id, user_id),
    UNIQUE (portal_id, group_id)
);

-- Structure de travail. `target_id` : page, entraînement ou fichier du portail (aucune clé étrangère : une
-- source supprimée définitivement garde sa place, avec un avertissement).
CREATE TABLE portal_nodes (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    portal_id UUID NOT NULL REFERENCES portals(page_id) ON DELETE CASCADE,
    parent_id UUID REFERENCES portal_nodes(id) ON DELETE CASCADE,
    position DOUBLE PRECISION NOT NULL DEFAULT 0,
    kind TEXT NOT NULL CHECK (kind IN ('section', 'page', 'study', 'file')),
    target_id UUID,
    -- Titre dans le portail (sections : obligatoire ; documents : à la place du leur).
    title TEXT,
    icon TEXT,
    with_subpages BOOLEAN NOT NULL DEFAULT FALSE,
    -- Projet : ses sources sont proposées en téléchargement.
    offer_sources BOOLEAN NOT NULL DEFAULT FALSE,
    -- Gardé dans la structure, jamais publié (ce qu'il contient non plus).
    hidden BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK ((kind = 'section') = (target_id IS NULL)),
    UNIQUE (portal_id, kind, target_id)
);
CREATE INDEX idx_portal_nodes_target ON portal_nodes(target_id);

-- Sous-pages retirées à la main d'un document relié « avec ses sous-pages » : elles ne reviennent pas seules.
CREATE TABLE portal_exclusions (
    portal_id UUID NOT NULL REFERENCES portals(page_id) ON DELETE CASCADE,
    page_id UUID NOT NULL,
    PRIMARY KEY (portal_id, page_id)
);

-- Identifiant public et stable d'un élément dans un portail : les adresses et la progression du visiteur
-- survivent aux publications, et l'identifiant de l'espace n'est jamais montré.
CREATE TABLE portal_keys (
    portal_id UUID NOT NULL REFERENCES portals(page_id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    source_id UUID NOT NULL,
    key TEXT NOT NULL,
    PRIMARY KEY (portal_id, kind, source_id),
    UNIQUE (portal_id, key)
);

-- Octets sur le disque (`uploads/portals/<portail>/<empreinte>`), une seule fois par portail.
CREATE TABLE portal_blobs (
    portal_id UUID NOT NULL REFERENCES portals(page_id) ON DELETE CASCADE,
    hash TEXT NOT NULL,
    size BIGINT NOT NULL,
    PRIMARY KEY (portal_id, hash)
);

-- Fichiers proposés en téléchargement, et logo : ils n'expirent pas et disparaissent avec le portail.
CREATE TABLE portal_files (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    portal_id UUID NOT NULL REFERENCES portals(page_id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    mime TEXT NOT NULL,
    size BIGINT NOT NULL,
    hash TEXT NOT NULL,
    role TEXT NOT NULL DEFAULT 'file' CHECK (role IN ('file', 'logo')),
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_portal_files_portal ON portal_files(portal_id);

-- Versions publiées (les cinq dernières).
CREATE TABLE portal_versions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    portal_id UUID NOT NULL REFERENCES portals(page_id) ON DELETE CASCADE,
    number INTEGER NOT NULL,
    -- Titre, menu, apparence, préambule LaTeX, styles de diagramme.
    site JSONB NOT NULL,
    published_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (portal_id, number)
);

-- Contenu figé, rangé par empreinte : inchangé d'une version à l'autre, il n'est gardé qu'une fois.
CREATE TABLE portal_contents (
    portal_id UUID NOT NULL REFERENCES portals(page_id) ON DELETE CASCADE,
    hash TEXT NOT NULL,
    body JSONB NOT NULL,
    -- Texte cherché par le visiteur.
    text TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (portal_id, hash)
);

-- Fichiers d'un contenu (images, PDF, notebook, sources), par nom.
CREATE TABLE portal_assets (
    portal_id UUID NOT NULL,
    content_hash TEXT NOT NULL,
    name TEXT NOT NULL,
    blob_hash TEXT NOT NULL,
    mime TEXT NOT NULL,
    PRIMARY KEY (portal_id, content_hash, name),
    FOREIGN KEY (portal_id, content_hash) REFERENCES portal_contents(portal_id, hash) ON DELETE CASCADE,
    FOREIGN KEY (portal_id, blob_hash) REFERENCES portal_blobs(portal_id, hash)
);

CREATE TABLE portal_items (
    version_id UUID NOT NULL REFERENCES portal_versions(id) ON DELETE CASCADE,
    portal_id UUID NOT NULL,
    key TEXT NOT NULL,
    kind TEXT NOT NULL,
    source_id UUID NOT NULL,
    title TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    PRIMARY KEY (version_id, key),
    FOREIGN KEY (portal_id, content_hash) REFERENCES portal_contents(portal_id, hash)
);
CREATE INDEX idx_portal_items_source ON portal_items(kind, source_id);
CREATE INDEX idx_portal_items_content ON portal_items(portal_id, content_hash);

-- Retrait immédiat d'une source, dans toutes les versions gardées. `p_portal` nul : tous les portails.
-- `p_unlink` (retrait demandé par quelqu'un) : le lien quitte aussi la structure ; une page propre y reste, masquée.
CREATE FUNCTION portal_withdraw(p_kind TEXT, p_source UUID, p_portal UUID, p_unlink BOOLEAN) RETURNS SETOF UUID AS $$
DECLARE
    pid UUID;
    n portal_nodes%ROWTYPE;
    own BOOLEAN;
BEGIN
    FOR pid IN
        SELECT p.page_id FROM portals p
         WHERE (p_portal IS NULL OR p.page_id = p_portal)
           AND (EXISTS (SELECT 1 FROM portal_items i JOIN portal_versions v ON v.id = i.version_id
                         WHERE v.portal_id = p.page_id AND i.kind = p_kind AND i.source_id = p_source)
                OR (p_unlink AND EXISTS (SELECT 1 FROM portal_nodes x WHERE x.portal_id = p.page_id AND x.kind = p_kind AND x.target_id = p_source)))
         ORDER BY p.page_id
         FOR UPDATE OF p
    LOOP
        DELETE FROM portal_items i USING portal_versions v
         WHERE v.id = i.version_id AND v.portal_id = pid AND i.kind = p_kind AND i.source_id = p_source;
        DELETE FROM portal_contents c
         WHERE c.portal_id = pid AND NOT EXISTS (SELECT 1 FROM portal_items i WHERE i.portal_id = pid AND i.content_hash = c.hash);
        UPDATE portals SET withdraw_rev = withdraw_rev + 1, updated_at = NOW() WHERE page_id = pid;
        IF p_unlink THEN
            SELECT * INTO n FROM portal_nodes x WHERE x.portal_id = pid AND x.kind = p_kind AND x.target_id = p_source;
            IF FOUND THEN
                own := p_kind = 'page' AND EXISTS (
                    WITH RECURSIVE anc AS (
                        SELECT id, parent_id, 0 AS depth FROM pages_all WHERE id = p_source
                        UNION ALL SELECT p.id, p.parent_id, anc.depth + 1 FROM pages_all p JOIN anc ON p.id = anc.parent_id WHERE anc.depth < 64
                    ) SELECT 1 FROM anc WHERE id = pid);
                IF own THEN
                    UPDATE portal_nodes SET hidden = TRUE WHERE id = n.id;
                ELSE
                    UPDATE portal_nodes SET parent_id = n.parent_id WHERE parent_id = n.id;
                    DELETE FROM portal_nodes WHERE id = n.id;
                END IF;
            END IF;
            IF p_kind = 'page' AND NOT COALESCE(own, FALSE) THEN
                INSERT INTO portal_exclusions (portal_id, page_id) VALUES (pid, p_source) ON CONFLICT DO NOTHING;
            END IF;
        END IF;
        RETURN NEXT pid;
    END LOOP;
END $$ LANGUAGE plpgsql;

-- Ce qui prend effet en ligne aussitôt, quel que soit le chemin emprunté dans l'application.
CREATE FUNCTION portal_page_changed() RETURNS trigger AS $$
BEGIN
    IF NEW.private_to IS NOT NULL AND OLD.private_to IS DISTINCT FROM NEW.private_to THEN
        -- Un portail personnel n'est jamais en ligne ; un document devenu personnel est retiré.
        UPDATE portals SET online = FALSE, cut_at = NOW() WHERE page_id = NEW.id AND online;
        PERFORM portal_withdraw('page', NEW.id, NULL, FALSE);
    END IF;
    IF NEW.deleted_at IS NOT NULL AND OLD.deleted_at IS NULL THEN
        UPDATE portals SET online = FALSE, must_publish = TRUE, cut_at = CASE WHEN online THEN NOW() ELSE cut_at END WHERE page_id = NEW.id;
    END IF;
    IF NEW.workspace_id <> OLD.workspace_id THEN
        -- Les documents publiés venaient de l'ancien espace : rien n'en est gardé.
        UPDATE portals SET online = FALSE, must_publish = TRUE, current_version = NULL, withdraw_rev = withdraw_rev + 1 WHERE page_id = NEW.id;
        DELETE FROM portal_versions WHERE portal_id = NEW.id;
        DELETE FROM portal_contents WHERE portal_id = NEW.id;
    END IF;
    RETURN NULL;
END $$ LANGUAGE plpgsql;
CREATE TRIGGER portal_page_changed AFTER UPDATE OF private_to, deleted_at, workspace_id ON pages_all
    FOR EACH ROW EXECUTE FUNCTION portal_page_changed();

CREATE FUNCTION portal_study_changed() RETURNS trigger AS $$
BEGIN
    IF NEW.private_to IS NOT NULL AND OLD.private_to IS DISTINCT FROM NEW.private_to THEN
        PERFORM portal_withdraw('study', NEW.id, NULL, FALSE);
    END IF;
    RETURN NULL;
END $$ LANGUAGE plpgsql;
CREATE TRIGGER portal_study_changed AFTER UPDATE OF private_to ON study_sets
    FOR EACH ROW EXECUTE FUNCTION portal_study_changed();
