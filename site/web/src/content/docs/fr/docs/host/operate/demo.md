---
title: "Faire tourner une démo publique"
seoTitle: "Démo publique de Looty : instance jetable à héberger"
description: "Héberger une démo publique de Looty : pile Docker séparée remise à zéro chaque nuit, avec une copie jetable de l’espace de démonstration par visiteur."
---

La démo publique de Looty est une pile à part, jamais une vraie instance : la connexion est remplacée par « Entrer dans la démo », et chaque visiteur reçoit une copie jetable de l’espace *Looty Démo* aux données fictives. Rien n’y est conservé.

```sh
mkdir -p /srv/looty-demo && cd /srv/looty-demo
curl -LO https://raw.githubusercontent.com/untypequicode/looty/main/docker-compose.demo.yml
curl -o .env https://raw.githubusercontent.com/untypequicode/looty/main/.env.demo.example
# DB_PASSWORD : openssl rand -hex 16
docker compose -f docker-compose.demo.yml up -d
```

La pile a sa propre base et ses propres volumes (`demo_postgres`, `demo_uploads`), ses propres noms de routeurs Traefik (`looty-demo`) et des limites de mémoire sur chaque conteneur. Faites pointer le DNS de `DEMO_DOMAIN` vers la machine et laissez votre Traefik joindre la pile (voir [Installer](/fr/docs/host/install/)).

## Ménage et remise à zéro de chaque nuit

- La copie d’un visiteur est supprimée 24 heures après sa création, quoi qu’il arrive.
- **Chaque nuit**, à `LOOTY_DEMO_RESET_HOUR` (3 par défaut, dans `CALENDAR_DEFAULT_TZ`, sinon UTC), le serveur supprime **toutes** les copies, expirées ou non : comptes, espaces et fichiers. Les personnes encore dans la démo recommencent avec une nouvelle copie à leur prochaine visite. `LOOTY_DEMO_RESET_HOUR=off` désactive la remise à zéro. Le modèle est généré par le code : il n’y a rien à restaurer.
- `LOOTY_DEMO_MAX_COPIES`, `LOOTY_DEMO_COPIES_PER_IP_HOUR`, `LOOTY_DEMO_MAX_FILE_MB` et `LOOTY_DEMO_MAX_COPY_MB` bornent la charge (voir la [référence des variables](/fr/docs/reference/environment/)).

## Rester à jour et surveillée

La démo suit automatiquement la dernière version web publiée. Copiez [`deploy/demo/update.sh`](https://github.com/untypequicode/looty/blob/main/deploy/demo/update.sh) dans le dossier de la pile, à côté de `docker-compose.demo.yml`, puis ajoutez cette ligne à la crontab de l'utilisateur qui lance Docker :

```cron
DEMO_ALERT_URL=https://ntfy.sh/<votre-sujet>
20 * * * * cd /srv/looty-demo && sh update.sh >> update.log 2>&1
```

Chaque heure, le script télécharge les images, lance « up -d » (Compose ne recrée que les conteneurs dont l'image a changé), attend la santé du serveur, du frontal et de la collaboration, puis supprime les anciennes images de ce projet qui ne sont plus étiquetées. Il saute l'heure de `LOOTY_DEMO_RESET_HOUR` pour ne jamais redémarrer un service pendant la remise à zéro. Il écrit une ligne par exécution dans `update.log`, en UTC, avec les versions et l'espace disque :

```text
2026-12-08T10:20:03Z status=ok changed=yes versions=[backend=0.81.0 frontend=0.81.0 collaboration=0.81.0] reclaimed=212MB disk=/:74%,docker:74%
```

Variables, à mettre dans la ligne cron ou dans l'environnement :

- `DEMO_ALERT_URL` : URL d'un sujet [ntfy](https://ntfy.sh). En cas d'échec, le script y poste un court message en texte brut. Vide : seulement le journal.
- `DEMO_DISK_MAX` (90 par défaut) : seuil d'alerte, en pour cent, pour `/` et pour le dossier de données de Docker.
- `DEMO_HEALTH_TIMEOUT` (180 par défaut) : secondes d'attente de la santé de chaque service après « up ».

Un échec (service non sain après la mise à jour, pull impossible, disque au-dessus du seuil) est écrit dans le journal et le script sort avec le code 1. L'heure est celle du serveur : réglez son fuseau sur celui de `LOOTY_DEMO_RESET_HOUR`.

**Rotation du journal.** Une ligne par heure fait environ 1 Mo par an. Faites tourner `update.log` avec `logrotate`, par exemple dans `/etc/logrotate.d/looty-demo` :

```text
/srv/looty-demo/update.log {
    weekly
    rotate 8
    compress
    missingok
    copytruncate
}
```

## Partager un réseau Docker avec votre vraie instance

Les services de la démo s’appellent `demo-postgres`, `demo-backend`, `demo-collaboration` et `demo-frontend` (avec des alias `looty-demo-*`) pour ne jamais entrer en collision avec le `postgres` ou le `backend` d’une autre pile sur un réseau partagé comme `traefik-public`. Gardez cette règle pour toute pile ajoutée : des noms ou alias uniques sur un réseau partagé. Lancez `up` sans `--remove-orphans`, sauf si vous donnez les deux fichiers `-f`, sinon les conteneurs de l’autre pile sont supprimés.

Surveillez `https://<DEMO_DOMAIN>/api/health` depuis un moniteur de disponibilité, et l’espace disque libre du volume qui contient `/var/lib/docker`.
