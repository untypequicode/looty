---
title: "Politique de confidentialité"
seoTitle: "Confidentialité de Looty : applications, serveur et site"
description: "Ce que les applications Looty gardent sur votre appareil, ce qu’elles envoient à votre serveur, les services que vous reliez, les durées et la suppression."
---

*Dernière mise à jour : 31 décembre 2026.*

Cette politique couvre le logiciel Looty : l’application de bureau pour Windows et Linux, l’application Android, l’application web et le serveur Looty. Elle couvre aussi ce site et la démo publique.

## En bref

- Looty est un logiciel libre que vous, votre équipe ou votre école hébergez. **Il n’y a pas de service Looty central** : les applications envoient votre contenu au serveur Looty que vous choisissez, pas au projet.
- Les applications de bureau et Android ne contiennent ni publicité, ni télémétrie, ni rapport de plantage envoyé au projet.
- Le projet ne vend pas de données et n’a pas accès à votre serveur.

## Qui est responsable

- **Votre serveur Looty** est géré par une personne ou une organisation, appelée ici l’administrateur : votre école, votre entreprise, un proche ou vous-même. C’est lui qui décide qui a un compte, ce qui est activé et combien de temps les données sont gardées. Il est responsable des données de ce serveur, et c’est à lui qu’il faut adresser toute demande à leur sujet.
- **Le projet Looty** est maintenu par [untypequicode](https://github.com/untypequicode). Il n’est responsable que de ce site et de la démo publique.

## Ce que l’application de bureau garde sur votre appareil

L’application a besoin de l’adresse d’un serveur et d’un compte sur ce serveur. Elle garde sur votre ordinateur :

| Données | Usage | Protection et durée |
| --- | --- | --- |
| Adresse du serveur et préférences | Se connecter et retenir vos choix | Jusqu’à ce que vous les changiez ou les supprimiez |
| Cookies de session | Rester connecté | Chiffrés avec une clé gardée dans le Gestionnaire d’identification de Windows ou le trousseau de Linux. Sans trousseau disponible, ils sont gardés en clair dans votre dossier personnel. Ils ne sont plus valables après la déconnexion, et sont supprimés quand vous changez de serveur |
| Copie hors ligne de ce que vous avez ouvert : tableaux, tâches, documents, agendas, mail, fichiers | Lire sans connexion | Non chiffrée par Looty. Depuis la version 0.10.0, ce qui n’a pas servi depuis 30 jours est retiré et le total est limité à 500 Mo. Supprimée quand vous vous déconnectez ou changez de serveur |
| Modifications faites hors ligne | Les envoyer au retour du serveur | Jusqu’à leur envoi, ou jusqu’à la déconnexion ou au changement de serveur (l’application demande d’abord s’il en reste) |
| Copies locales des documents ouverts dans l’éditeur, et réglages d’affichage | Modifier hors ligne et fusionner | Dans le stockage de la vue web de l’application. Les documents sont supprimés quand vous vous déconnectez ou changez de serveur, **depuis la version 0.10.2**. Les réglages d’affichage restent |
| Journal technique | Comprendre un problème | 3 fichiers quotidiens au plus. Jamais envoyé |

La copie hors ligne n’est pas chiffrée par Looty : protégez votre ordinateur avec un mot de passe de session et le chiffrement du disque.

L’application Android garde aussi une copie hors ligne de votre contenu et votre session sur l’appareil, dans son stockage privé, exclu des sauvegardes d’Android.

### Supprimer les données de votre appareil

1. **Déconnectez-vous** dans l’application : la copie hors ligne et les documents locaux sont supprimés. Il faut être connecté au serveur. Avant la version 0.10.2, les documents ouverts dans l’éditeur restaient, et changer de serveur ne supprimait pas la copie du précédent : mettez d’abord l’application à jour.
2. Désinstallez l’application. Sous Windows, cochez l’option qui supprime les données de l’application : elle retire le stockage de la vue web.
3. Supprimez ce qui reste, si vous le souhaitez. Sous Windows : les dossiers `looty` dans `%APPDATA%` et `%LOCALAPPDATA%`. Sous Linux : `looty` dans `~/.config`, `~/.local/share`, `~/.local/state` et `~/.cache`, et `~/.local/share/app.looty.desktop`.

Sous Android, désinstaller l’application ou effacer son stockage supprime tout.

## Ce qui est envoyé à votre serveur Looty

Les applications se synchronisent avec le serveur que vous avez choisi. Selon ce que vous utilisez, il garde :

- **votre compte** : nom, adresse e-mail, photo, moyen de connexion, rôles et groupes ;
- **votre contenu** : tâches, commentaires, documents, fichiers, agendas, projets, entraînements, et leur historique ;
- **les connexions que vous ajoutez** (mail, agendas, Moodle, Jupyter, IA, GitHub) : adresses, mots de passe et jetons, chiffrés par le serveur ;
- **l’activité** : pages consultées, sessions et actions, montrées aux administrateurs sous forme de statistiques ;
- **des données de sécurité** : tentatives de connexion échouées, avec l’adresse e-mail ou l’adresse IP.

Les autres personnes voient votre contenu selon les droits réglés dans chaque espace. Un lien public, un site publié ou un portail est visible par toute personne qui y a accès. L’administrateur a un accès technique au serveur et à sa base de données.

## Appels audio et vidéo

Le son, la vidéo et les écrans partagés passent directement entre les participants, chiffrés. Looty ne les enregistre pas. Les participants peuvent voir l’adresse IP des autres. Pour établir la connexion, l’application contacte un serveur STUN, qui voit votre adresse IP : celui de Google par défaut, sauf si l’administrateur en a choisi un autre. L’administrateur peut aussi mettre en place un relais, qui transporte alors les flux chiffrés. Le micro, la caméra et l’écran ne servent que lorsque vous les activez.

## Autres services

Looty ne contacte d’autres services que pour les fonctions ci-dessous. Chaque service applique sa propre politique de confidentialité.

| Service | Quand | Ce qu’il reçoit |
| --- | --- | --- |
| Fournisseur d’identité | Si votre serveur en utilise un pour la connexion | Ce qu’il faut pour vous connecter |
| Fournisseur de mail (IMAP, SMTP) | Si vous reliez une boîte, ou si le serveur envoie des e-mails | Vos identifiants pour cette boîte, et les messages lus ou envoyés |
| CalDAV et flux d’agenda | Si vous ajoutez un agenda | Vos identifiants pour cet agenda, et les événements et tâches synchronisés |
| Moodle | Si vous reliez votre compte | Votre jeton Moodle et vos demandes |
| Jupyter, tunnel vers un PC | Si un projet en utilise un | Le code et les fichiers exécutés |
| Fournisseur d’IA (OpenAI, Anthropic, Google, Perplexity ou un serveur de votre choix) | Si vous ajoutez une connexion à l’assistant | Vos messages, et le contenu que vous joignez ou que l’assistant lit avec vos droits |
| Outils d’IA externes (MCP) | Si vous en connectez un | Ce que l’outil lit dans les espaces choisis |
| GitHub | Si vous reliez un tableau | Les tickets et commentaires liés |
| Services push (éditeur du navigateur, distributeur UnifiedPush) | Si vous activez les notifications push dans un navigateur ou sur Android | L’adresse de livraison de votre appareil et un message chiffré |
| Webhooks | Si un administrateur en ajoute un | Les événements choisis |
| jsDelivr et dépôts de paquets | Si vous exécutez un notebook Python ou R dans l’application | Votre adresse IP et le nom des bibliothèques |
| Sites dont des images ou des vidéos sont intégrées à votre contenu | Quand vous les affichez | Votre adresse IP |
| Mesure d’audience (Umami) | Seulement si l’administrateur de votre serveur l’a mise en place | Les pages consultées sur ce serveur |

Le projet n’a aucun sous-traitant qui traite le contenu de votre serveur, puisqu’il ne reçoit pas ce contenu.

### Mises à jour

- **Windows** : l’application cherche une nouvelle version sur GitHub toutes les 6 heures, puis la télécharge et l’installe. GitHub voit votre adresse IP et des informations techniques sur la requête. Aucun compte ni contenu n’est envoyé.
- **Linux** : votre gestionnaire de paquets cherche les mises à jour à l’adresse avec laquelle il est réglé.
- **Android** : la version du site interroge ce site, ou GitHub s’il est injoignable. La version F-Droid laisse les mises à jour à F-Droid.
- **Serveur** : il lit la liste des versions sur GitHub seulement si l’administrateur l’a accepté.

Sous Windows, Looty affiche son interface avec Microsoft Edge WebView2, un composant du système couvert par la [déclaration de confidentialité de Microsoft](https://privacy.microsoft.com/privacystatement).

## Combien de temps le serveur garde les données

Votre contenu reste jusqu’à ce que vous, ou une personne qui en a le droit, le supprimiez. Par défaut :

- une session se termine après 14 jours sans utilisation ;
- les tentatives de connexion échouées sont supprimées après un jour ;
- les statistiques d’utilisation sont supprimées après 400 jours ;
- les e-mails envoyés à Looty pour créer des tâches sont supprimés après 30 jours, durée que l’administrateur peut changer (15 à 365 jours) ;
- si vous demandez la suppression de votre compte, elle a lieu après 14 jours, délai que l’administrateur peut changer. Vous pouvez annuler jusque-là.

Les sauvegardes faites par l’administrateur peuvent garder plus longtemps des données supprimées. Demandez-lui la durée.

## Vos choix et vos droits

- **Accès et export** : dans les réglages de votre compte, téléchargez une archive de vos données.
- **Rectification** : modifiez votre profil et votre contenu dans l’application.
- **Suppression** : demandez la suppression de votre compte dans les mêmes réglages. Vos éléments personnels sont supprimés. Ce que vous avez écrit dans des espaces partagés reste, sous le nom « Deleted user ».
- **Retrait du consentement** : déconnectez un service, révoquez une clé, coupez les notifications, ou refusez le micro et la caméra, à tout moment. Toutes ces fonctions sont facultatives.
- **Opposition, limitation ou toute autre demande** : écrivez à l’administrateur de votre serveur. Dans l’Union européenne, vous pouvez aussi saisir votre autorité de protection des données (en France, la [CNIL](https://www.cnil.fr)).

## Sécurité

Les mots de passe et jetons des services reliés sont chiffrés sur le serveur, et les mots de passe des comptes locaux sont hachés. Les fichiers ne sont servis qu’aux personnes qui ont le droit de les ouvrir. La connexion au serveur est chiffrée quand son adresse commence par `https://`, ce que l’administrateur doit mettre en place. Les mises à jour Windows ne sont installées que si leur signature est valide. Aucun système n’est parfaitement sûr : signalez une faille comme l’explique la [politique de sécurité](https://github.com/untypequicode/looty/blob/main/SECURITY.md).

## Enfants

Looty ne s’adresse pas aux enfants en particulier. Une école qui l’utilise avec des mineurs doit s’assurer d’avoir le consentement ou la base légale nécessaire.

## Ce site et la démo

- **Site** : il ne demande pas de compte et ne pose aucun cookie publicitaire. Il mesure son audience avec [Umami](https://umami.is), installé sur un serveur du projet : page vue, site de provenance, navigateur, système, langue, taille d’écran, type d’appareil, pays, et clics sur quelques boutons comme le téléchargement. Umami n’utilise pas de cookie et ne garde pas votre adresse IP. Les navigateurs qui envoient « Do Not Track » ne sont pas mesurés. Votre choix de thème reste dans votre navigateur. Comme pour tout site, le serveur reçoit votre adresse IP pour vous répondre.
- **Téléchargements** : ils peuvent venir de ce site ou de GitHub.
- **Démo publique** : elle contient des données fictives. Votre copie est supprimée après environ 24 heures. Jusque-là, votre adresse IP est gardée avec elle pour limiter les abus. N’y entrez pas de données personnelles.

## Changements et contact

Les changements de cette politique sont publiés sur cette page, avec une nouvelle date. L’[historique de la page](https://github.com/untypequicode/looty/commits/main/site/web/src/content/docs/fr/privacy.md) est public.

Pour une question sur cette politique, le site ou la démo, ouvrez un [ticket sur GitHub](https://github.com/untypequicode/looty/issues). Les tickets sont publics : n’y mettez pas de données personnelles. Pour les données d’un serveur Looty, contactez son administrateur.
