---
title: "Stockages externes"
seoTitle: "Joindre des fichiers Nextcloud, Google Drive et WebDAV"
description: "Joignez les fichiers de Nextcloud, OpenCloud, Seafile, d’un NAS ou de Google Drive à un document ou une tâche de Looty, par un lien ou une copie, sans synchronisation."
---

Joignez à un document ou à une tâche des fichiers rangés ailleurs, sans les télécharger d’abord. Vous seul parcourez vos fichiers.

## Connecter un stockage

Dans *Paramètres > Connexions > Stockages externes*, ou directement dans la fenêtre où vous choisissez vos fichiers, sélectionnez **Connecter un stockage**. L’adresse du serveur suffit en général : Looty trouve le dossier WebDAV.

| Service | Ce qu’il faut |
|---|---|
| Nextcloud | Son adresse. Une fenêtre de Nextcloud demande votre accord. Votre mot de passe reste chez Nextcloud : Looty reçoit un mot de passe d’application, visible dans les réglages de sécurité de Nextcloud. |
| OpenCloud | Un jeton d’application créé dans votre compte. Il expire : sélectionnez alors **Reconnecter** et indiquez-en un nouveau. |
| ownCloud | Un mot de passe d’application. |
| Seafile | WebDAV, qu’un administrateur doit activer. Les bibliothèques chiffrées ne sont pas accessibles. |
| NAS et autres serveurs | Un identifiant et un mot de passe, de préférence réservés à Looty. Si le dossier n’est pas trouvé, indiquez son adresse WebDAV complète. |

Si l’adresse est refusée parce qu’elle est sur un réseau local, un administrateur peut l’autoriser avec [`STORAGE_ALLOW_PRIVATE`](/fr/docs/host/services/#stockages-externes).

### Google Drive

Il n’y a rien à connecter : choisissez l’onglet **Google Drive** au moment de joindre un fichier. Google ouvre sa propre fenêtre, et Looty n’a accès qu’aux fichiers que vous y choisissez. Si l’onglet n’apparaît pas, un administrateur doit [activer Google Drive](/fr/docs/host/services/#google-drive).

## Joindre des fichiers

- **Dans un document** : tapez `/` et choisissez **Fichier d’un stockage externe**, aussi présent dans le menu *Insérer* de la barre d’outils.
- **Sur une tâche** : utilisez le bouton en forme de nuage des *Pièces jointes*.

Cochez un ou plusieurs fichiers, choisissez comment les joindre, puis sélectionnez **Joindre** :

- **Lien** : le fichier reste dans le stockage. Seules les personnes qui y ont accès l’ouvrent : partagez-le là-bas si besoin. Sur Seafile, un NAS et les autres serveurs sans page web par fichier, le lien ouvre l’adresse WebDAV et demande un identifiant : préférez une copie pour les personnes qui n’en ont pas.
- **Copie** : le fichier est copié dans Looty, 50 Mo au plus. Toutes les personnes qui voient la page ou la tâche peuvent le lire, et il ne suit plus l’original. Les documents Google sont copiés en PDF, et les feuilles de calcul en Excel.

Un fichier impossible à copier est joint par un lien. Looty retient dans ce navigateur votre dernier dossier et votre dernier choix.

## Reconnecter ou déconnecter

**Reconnecter**, dans *Paramètres > Connexions > Stockages externes*, remplace un mot de passe ou un jeton changé ou expiré. Looty le propose aussi quand le stockage refuse la connexion.

**Déconnecter** retire le compte de Looty et, pour Nextcloud, révoque le mot de passe d’application. Les liens et les copies déjà ajoutés restent en place.

Pour Google Drive, Looty ne garde aucun accès. Vous pouvez le retirer des [connexions de votre compte Google](https://myaccount.google.com/connections).

Pour l’instant, les stockages s’utilisent depuis le web et l’application de bureau.
