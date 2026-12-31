---
title: "Portails sur leur propre domaine"
seoTitle: "Donner son nom de domaine à un portail Looty"
description: "Servir un portail Looty sur son propre nom de domaine : DNS, certificat HTTPS, configuration de Caddy et de Traefik, et ce qui y répond ou non."
---

Un [portail](/fr/docs/use/features/portals/) peut avoir sa propre adresse, comme `cours.exemple.fr`. Seul un **administrateur de l’instance** peut la donner, car il faut aussi un enregistrement DNS, un certificat et une route dans votre reverse proxy.

Sur ce domaine, **seul le portail répond** : ni connexion, ni API, ni MCP, ni webhooks, ni temps réel, ni fichiers de Looty, même à qui envoie sa session. L’adresse habituelle du portail marche toujours, et mène les visiteurs au domaine.

:::caution
Cette adresse n’est pas secrète : un nom de domaine se devine, et les certificats sont listés publiquement. Sans mot de passe, tout le monde peut lire le portail. Les moteurs de recherche restent priés de l’ignorer, sauf si le portail les accepte.
:::

| Accès au portail | Sur son domaine |
|---|---|
| Toute personne qui a l’adresse | S’ouvre directement |
| Mot de passe | Demande le mot de passe |
| Comptes | Renvoie vers l’adresse habituelle de Looty, où l’on se connecte |

## 1. DNS

Faites mener le domaine à la machine de votre reverse proxy, la même que pour Looty :

```text
cours.exemple.fr.  CNAME  looty.exemple.fr.
```

Utilisez des enregistrements `A` et `AAAA` avec les adresses de la machine si le domaine n’accepte pas de `CNAME` (la racine d’un domaine, par exemple). Attendez que `dig +short cours.exemple.fr` donne la bonne adresse : le certificat en dépend.

Préférez un domaine qui ne sert à rien d’autre. L’adresse de l’instance est refusée.

## 2. Reverse proxy et certificat

Envoyez **tout le domaine au service `frontend`, port 3000**, et rien aux deux autres. Il transmet au serveur ce dont le portail a besoin. `BASE_URL` et `APP_DOMAIN` ne changent pas.

### Avec Caddy

Ajoutez un bloc au `Caddyfile`, à côté de celui de l’instance :

```text
cours.exemple.fr {
	reverse_proxy frontend:3000
}
```

Puis chargez-le. Caddy obtient le certificat tout seul :

```sh
docker compose exec caddy caddy reload --config /etc/caddy/Caddyfile
```

Si votre éditeur a remplacé le fichier au lieu de le modifier, le conteneur voit encore l’ancien : utilisez `docker compose restart caddy`. Gardez une copie du bloc : remplacer le `Caddyfile` lors d’une mise à jour le supprime.

### Avec Traefik

Ajoutez un routeur au service `frontend`, dans un fichier `docker-compose.override.yml` à côté de `docker-compose.yml`. Remplacez `looty` par votre `APP_NAME` :

```yaml
services:
  frontend:
    labels:
      - "traefik.http.routers.looty-cours.rule=Host(`cours.exemple.fr`)"
      - "traefik.http.routers.looty-cours.service=looty-web"
      # Le même point d’entrée et le même résolveur de certificats que le routeur looty-web :
      - "traefik.http.routers.looty-cours.entrypoints=websecure"
      - "traefik.http.routers.looty-cours.tls.certresolver=letsencrypt"
```

Omettez les deux dernières lignes si votre point d’entrée les fixe déjà pour tous les routeurs. Si vous lancez Compose avec `-f`, ajoutez ce fichier à la commande. Ensuite :

```sh
docker compose up -d frontend
```

Pour plusieurs portails, ajoutez un routeur par domaine, chacun avec son nom.

### Avec un autre proxy

Envoyez le domaine au port 3000 de `frontend` et transmettez les en-têtes `Host`, `X-Forwarded-For` et `X-Forwarded-Proto`. `Host` doit être le domaine demandé par le visiteur : c’est ainsi que Looty sait quel portail montrer. Avec nginx :

```nginx
server {
    listen 443 ssl;
    server_name cours.exemple.fr;
    # ssl_certificate et ssl_certificate_key de ce domaine
    client_max_body_size 25m;
    location / {
        proxy_pass http://frontend:3000;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $remote_addr;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}
```

## 3. Donner le domaine au portail

Faites-le si possible **avant** que le proxy ne serve le domaine : d’ici là, il montrerait la page de connexion de Looty.

- Depuis le portail : onglet **Accès**, *Nom de domaine*.
- Depuis **Administration > Utilisateurs et espaces > Liens publics**, avec le bouton en forme de globe d’un portail en ligne.

Ouvrez ensuite `https://cours.exemple.fr`. Le changement peut prendre dix secondes. Pour vérifier que rien d’autre ne répond :

```sh
curl -s -o /dev/null -w '%{http_code}\n' https://cours.exemple.fr/api/health   # 404
```

## L’ancien lien

Les visiteurs qui ouvrent l’adresse habituelle sont menés au domaine, au même document. Cela commence quand le domaine a été ouvert une première fois : une erreur de DNS ou de proxy ne ferme donc pas le portail. Pour l’arrêter : onglet **Accès**, *Rediriger l’ancien lien vers le domaine*.

- La progression des entraînements et les copies hors ligne restent dans le navigateur pour une seule adresse : elles repartent de zéro sur le domaine. Coupez la redirection si des visiteurs sont au milieu d’un entraînement.
- Le mot de passe est redemandé une fois.
- Les membres de l’espace, connectés à l’adresse habituelle, y restent. Tout le monde aussi quand le portail est réservé aux comptes.

## Reprendre un domaine

**Retirez le domaine**, aux mêmes endroits. Le portail reste ouvert à son adresse habituelle, qui ne redirige plus.

Un domaine retiré, ou dont le portail a été supprimé, reste listé dans **Administration > Utilisateurs et espaces > Liens publics** et ne montre rien, ni portail ni Looty. Une fois son enregistrement DNS ou sa route supprimés, **Oublier** l’enlève de la liste. L’oublier alors qu’il mène encore à votre serveur y ouvrirait tout Looty.

## Bon à savoir

- Un portail non publié, terminé ou coupé dit qu’il n’est pas disponible, sur son domaine aussi.
- Changer l’adresse secrète du portail ne change pas son domaine.
- Personne n’est connecté sur le domaine : les membres de l’espace y donnent le mot de passe comme tout le monde, et leurs visites sont comptées.
- Le cookie de session de Looty n’arrive jamais sur ce domaine. Le seul cookie y retient, 30 jours, que le mot de passe a été donné.
- Le domaine doit être en HTTPS quand `BASE_URL` l’est : sinon le mot de passe est redemandé à chaque page.
