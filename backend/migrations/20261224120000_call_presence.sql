-- Qui est dans chaque salle d'appel, écrit par le serveur de collaboration (seul à le savoir) pour les applications qui
-- n'ouvrent pas la signalisation. Copie jetable d'un état en mémoire : UNLOGGED, vidée au démarrage de ce serveur, et une
-- ligne sans nouvelles depuis 90 s est ignorée.
CREATE UNLOGGED TABLE call_presence (
    room TEXT PRIMARY KEY,
    people JSONB NOT NULL,
    seen_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
