---
title: "Mises à jour et épinglage de version"
seoTitle: "Mettre à jour Looty et épingler une version"
description: "Mettre à jour une instance Looty avec docker compose pull, ou rester sur une version précise avec LOOTY_VERSION, après lecture des notes de version."
---

Par défaut les fichiers compose utilisent les images `latest` :

```sh
docker compose pull && docker compose up -d
```

Pour rester sur une version, mettez `LOOTY_VERSION=<x.y.z>` dans `.env` (la version de la release web) et lancez les mêmes commandes quand vous décidez d’avancer. Lisez les notes de version (dans l’app, *Nouveautés*, ou sur GitHub) avant de mettre à jour, et **sauvegardez d’abord**. Les migrations de la base se font automatiquement au démarrage.

Quand une version change les fichiers compose (par exemple le stockage de PostgreSQL en 0.30), les notes de version le disent : téléchargez le nouveau fichier compose de la release et comparez-le au vôtre.

## Être prévenu des nouvelles versions

Looty demande aux super-administrateurs s'ils veulent être prévenus. Le choix se change dans *Administration > Instance > Mises à jour* ; `LOOTY_UPDATE_CHECK`, si elle est définie, l'emporte et verrouille le réglage.

Une fois activé, le serveur lit la liste des versions sur GitHub toutes les 6 heures. Chaque super-administrateur reçoit une seule notification par version (et un e-mail si l'instance en envoie), à couper dans ses réglages de notifications. Aucune donnée de l'instance n'est envoyée, et Looty ne se met jamais à jour tout seul.
