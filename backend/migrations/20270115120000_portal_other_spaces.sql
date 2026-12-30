-- Portails : documents reliés depuis un autre espace (ADR 0028, #615).

-- Espace d'où vient un document relié, quand ce n'est pas celui du portail. L'autorisation a été donnée pour cet
-- espace-là : un document déplacé ailleurs ensuite ne sort plus tant qu'il n'est pas relié de nouveau.
ALTER TABLE portal_nodes ADD COLUMN source_workspace UUID;

-- Comme avant, et : un document rangé dans l'espace personnel de quelqu'un est retiré aussitôt, comme un document
-- devenu personnel.
CREATE OR REPLACE FUNCTION portal_page_changed() RETURNS trigger AS $$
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
        IF EXISTS (SELECT 1 FROM workspaces WHERE id = NEW.workspace_id AND personal_of IS NOT NULL) THEN
            PERFORM portal_withdraw('page', NEW.id, NULL, FALSE);
        END IF;
    END IF;
    RETURN NULL;
END $$ LANGUAGE plpgsql;

CREATE OR REPLACE FUNCTION portal_study_changed() RETURNS trigger AS $$
BEGIN
    IF (NEW.private_to IS NOT NULL AND OLD.private_to IS DISTINCT FROM NEW.private_to)
       OR (NEW.workspace_id <> OLD.workspace_id AND EXISTS (SELECT 1 FROM workspaces WHERE id = NEW.workspace_id AND personal_of IS NOT NULL)) THEN
        PERFORM portal_withdraw('study', NEW.id, NULL, FALSE);
    END IF;
    RETURN NULL;
END $$ LANGUAGE plpgsql;
DROP TRIGGER portal_study_changed ON study_sets;
CREATE TRIGGER portal_study_changed AFTER UPDATE OF private_to, workspace_id ON study_sets
    FOR EACH ROW EXECUTE FUNCTION portal_study_changed();

-- Supprimé définitivement (ou avec son espace) : plus personne n'y pourrait le retirer d'un portail d'un autre espace,
-- donc il l'est ici. Dans l'espace du portail, rien ne change : il reste en ligne, avec un avertissement.
CREATE FUNCTION portal_source_deleted() RETURNS trigger AS $$
DECLARE pid UUID;
BEGIN
    FOR pid IN SELECT DISTINCT i.portal_id FROM portal_items i JOIN pages_all p ON p.id = i.portal_id
                WHERE i.kind = TG_ARGV[0] AND i.source_id = OLD.id AND p.workspace_id <> OLD.workspace_id ORDER BY 1
    LOOP
        PERFORM portal_withdraw(TG_ARGV[0], OLD.id, pid, FALSE);
    END LOOP;
    RETURN NULL;
END $$ LANGUAGE plpgsql;
CREATE TRIGGER portal_source_deleted AFTER DELETE ON pages_all FOR EACH ROW EXECUTE FUNCTION portal_source_deleted('page');
CREATE TRIGGER portal_source_deleted AFTER DELETE ON study_sets FOR EACH ROW EXECUTE FUNCTION portal_source_deleted('study');
