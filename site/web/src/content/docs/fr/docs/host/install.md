---
title: "Installation détaillée"
seoTitle: "Installer Looty : Docker Compose, Caddy, Traefik, NixOS"
description: "Installation détaillée de Looty avec Docker Compose : Caddy, Traefik, proxy existant et NixOS, avec épinglage de version par LOOTY_VERSION."
---

Les fichiers compose sont produits depuis `deploy/templates/` par `deploy/render.sh` : modifiez les modèles, pas les fichiers produits. Épinglez une version avec `LOOTY_VERSION=<x.y.z>` dans `.env`.

## Avec Caddy (pas de proxy existant)

Suivez l’[installation rapide](/fr/docs/host/quick-install/). Le `Caddyfile` route tout et obtient les certificats HTTPS.

## Avec Traefik

Prenez seulement le fichier compose ; le routage est dans ses étiquettes :

```sh
curl -LO https://github.com/untypequicode/looty/releases/latest/download/docker-compose.yml
curl -o .env https://raw.githubusercontent.com/untypequicode/looty/main/.env.example
```

Par défaut, les étiquettes ne fixent ni point d’entrée ni certificat : Traefik doit joindre le réseau de la pile et servir HTTPS sur ses points d’entrée, par exemple `--entrypoints.websecure.http.tls.certResolver=<résolveur>`. `APP_NAME` et `APP_DOMAIN` dans `.env` nomment les routeurs et la règle d’hôte.

Pour que les étiquettes portent les noms de votre Traefik, remplissez la section **Votre Traefik** du [générateur de configuration](/fr/install/) (ou passez `--traefik-network`, `--traefik-entrypoint` et `--traefik-resolver` à `install.sh`). Les fichiers générés contiennent alors `TRAEFIK_ENTRYPOINT` (point d’entrée des routeurs), `TRAEFIK_CERT_RESOLVER` (résolveur de certificats) et `TRAEFIK_NETWORK` (réseau Docker externe existant, que les services rejoignent et que nomme l’étiquette `traefik.docker.network`). Voir la [référence des variables](/fr/docs/reference/environment/).

### Plusieurs piles Looty sur un même réseau Traefik

Si Traefik joint vos piles par un réseau externe partagé (par exemple `traefik-public`) et que vous y rattachez les services de deux piles Looty, Docker répond au nom `backend` par les adresses de toutes les piles. Un service d’une pile peut alors joindre le backend de l’autre et recevoir des erreurs 401 (l’éditeur n’arrive plus à se connecter, par exemple). Les fichiers compose l’évitent : chaque pile joint ses services par des noms qui contiennent `APP_NAME`, `${APP_NAME}-backend` et `${APP_NAME}-collaboration`, déclarés comme alias réseau et utilisés par `BACKEND_URL` et `COLLAB_URL`.

- Donnez à chaque pile son propre `APP_NAME` dans `.env` (par exemple `looty` et `looty-demo`) ; le fichier compose de la démo utilise `looty-demo`.
- Ne rattachez au réseau partagé que les services que Traefik doit joindre (en général les trois), et n’y déclarez jamais d’alias générique comme `backend`.
- Gardez `postgres` hors du réseau partagé.

## Derrière un autre reverse proxy

Utilisez le fichier compose Traefik et routez, WebSockets activés :

| Chemin | Cible |
|---|---|
| `/api`, `/uploads`, `/pages`, `/dav`, `/.well-known/caldav` | backend, port 8080 |
| `/collab` | collaboration, port 8082, **préfixe retiré** |
| tout le reste | frontend, port 3000 |

Le `Caddyfile` en est un exemple qui fonctionne. Transmettez les en-têtes `Host` et `X-Forwarded-*`. Pour servir un portail sur un autre domaine, voir [Portails sur leur propre domaine](/fr/docs/host/portal-domains/).

### Adresses appelées par d'autres services

Si votre proxy demande une connexion avant d'atteindre Looty (Authelia, Authentik, Cloudflare Access…) ou filtre par adresse, laissez passer ces chemins. Looty contrôle lui-même chacun de ces appels.

| Chemin | Appelé par | Contrôlé par | Si on le bloque |
|---|---|---|---|
| `/api/hooks/github` | GitHub | signature du message | les issues sont mises à jour toutes les cinq minutes, et non tout de suite |
| `/api/github/webhook` | GitHub, pour les applications créées avant la 0.123.0 | signature du message | idem |
| `/api/hooks/board/…` | [webhooks entrants](/fr/docs/use/features/incoming-webhooks/) | secret dans l'adresse | aucune tâche n'est créée |
| `/api/mcp` | [Claude et autres outils](/fr/docs/use/features/ai-tools/) | clé dans `Authorization` | l'outil ne peut pas se connecter |
| `/api/ics/…` | abonnements à un calendrier | secret dans l'adresse | le calendrier ne se met plus à jour |
| `/dav`, `/.well-known/caldav` | applications CalDAV | mot de passe d'application | la synchronisation s'arrête |
| `/api/tunnels/agent` | [tunnels PC](/fr/docs/host/operate/tunnels/) | jeton de tunnel dans `Authorization` | l'ordinateur ne peut pas se connecter |

Transmettez sans les modifier les en-têtes `Authorization` et `X-Hub-Signature-256` ainsi que le corps : un corps réécrit ne correspond plus à sa signature. Certaines adresses contiennent un secret (`/api/hooks/board/`, `/api/ics/`) : masquez-les dans les journaux du proxy si d'autres personnes les lisent.

Les applications Android et de bureau utilisent le reste de `/api` : une page de connexion devant tout Looty les empêche de fonctionner.

Pour exempter les webhooks et MCP d'une page de connexion :

```text
# Caddy, avec Authelia
looty.example.org {
	@login not path /api/hooks/* /api/github/webhook /api/mcp /api/mcp/*
	forward_auth @login authelia:9091 {
		uri /api/authz/forward-auth
	}
	# puis le routage du Caddyfile fourni
}
```

```nginx
# nginx, à côté des emplacements protégés par auth_request
location ~ ^/api/(hooks/|github/webhook$|mcp(/|$)) {
    auth_request off;
    # Images envoyées par MCP : 10 Mo, un peu plus en base64.
    client_max_body_size 20m;
    proxy_pass http://backend:8080;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-For $remote_addr;
    proxy_set_header X-Forwarded-Proto $scheme;
}
```

```yaml
# Traefik, étiquettes du service backend : un routeur sans le middleware de connexion. Remplacez looty par votre APP_NAME, et reprenez les étiquettes entrypoints et tls du routeur looty-api.
- "traefik.http.routers.looty-hooks.rule=Host(`looty.example.org`) && (PathPrefix(`/api/hooks/`) || Path(`/api/github/webhook`) || PathPrefix(`/api/mcp`))"
- "traefik.http.routers.looty-hooks.priority=1000"
- "traefik.http.routers.looty-hooks.service=looty-api"
```

#### Sur un domaine séparé

Une instance accessible seulement depuis votre réseau peut quand même recevoir des webhooks : donnez-leur un domaine public, qui mène à ces chemins et à rien d'autre.

```text
hooks.example.org {
	@integrations path /api/hooks/* /api/github/webhook /api/mcp /api/mcp/*
	handle @integrations {
		reverse_proxy backend:8080
	}
	# Tout le reste demeure privé.
	handle {
		respond 404
	}
}
```

Réglez ensuite `INTEGRATIONS_BASE_URL=https://hooks.example.org` dans `.env` et redémarrez. Looty affiche cette adresse pour les nouveaux webhooks et pour MCP, et la donne à GitHub à la création de l'application. Les adresses déjà données à un outil ne changent pas toutes seules : mettez-les à jour chez lui. Pour une application GitHub existante, changez la *Webhook URL* dans ses réglages sur GitHub.

*Administration > Santé et statistiques > Diagnostic* vérifie que Looty répond à chacune de ces adresses, y compris celle que GitHub appelle vraiment. Le contrôle part du serveur : il ne prouve pas qu'elles sont ouvertes depuis Internet.

### Délais et connexions longues

L'édition en direct (`/collab`) et les notifications (`/api/ws`) sont des WebSockets qui restent ouverts des heures. Le serveur de collaboration envoie un ping toutes les 15 secondes, mais un proxy qui coupe les connexions sur sa propre minuterie provoque des déconnexions périodiques (souvent toutes les une à deux minutes) qui laissent les pages en lecture seule jusqu'à la reconnexion. Relevez ces limites :

- **Traefik** : réglez les délais du point d'entrée, par exemple `--entrypoints.websecure.transport.respondingTimeouts.readTimeout=0` et `--entrypoints.websecure.transport.respondingTimeouts.idleTimeout=300s` (un délai de lecture de 60 s et un délai d'inactivité de 120 s coupent les WebSockets inactifs).
- **nginx** : `proxy_read_timeout 3600s;` et `proxy_send_timeout 3600s;` sur les emplacements `/collab` et `/api/ws`, avec `proxy_http_version 1.1` et les en-têtes `Upgrade` / `Connection`.
- **Cloudflare** : une connexion sans trafic pendant 100 secondes est fermée. Le ping de 15 secondes la maintient, mais ne placez pas les chemins WebSocket derrière une règle qui les met en tampon ou les réécrit.

## NixOS

Le flake fournit un module NixOS, `services.looty` : voir [NixOS](/fr/docs/host/nixos/).
