---
title: "Portails : un mini-site depuis votre espace"
seoTitle: "Publier un mini-site depuis votre espace Looty"
description: "Réunissez des pages, projets, présentations et fichiers d’un espace Looty dans un site soigné, puis partagez-le par lien, avec un mot de passe ou avec des comptes."
---

Un **portail** est un mini-site fait à partir d’un espace : une page d’accueil écrite pour lui, des documents qui existent déjà et des fichiers, dans l’ordre de votre choix. Par exemple, les cours de l’année passée transmis à la nouvelle promo, rangés par semestre et par matière.

Les visiteurs lisent une **copie figée**, faite au moment où vous cliquez sur *Publier*. Ce qui se passe ensuite dans l’espace y reste, jusqu’à la publication suivante.

## Créer un portail

Dans les documents, choisissez **Nouveau > Portail**. Il prend sa place dans l’arbre, comme une page. Dans l’onglet **Contenu** :

- **Nouvelle page** écrit une page pour le portail, par exemple un accueil. C’est une page ordinaire rangée sous lui : on peut l’écrire à plusieurs, et elle a un historique. Une page créée sous le portail depuis la barre latérale y entre aussi.
- **Relier un document** choisit des pages, projets, présentations ou entraînements de l’espace, ou [d’un autre](#documents-dun-autre-espace). Ils ne sont ni déplacés ni dupliqués. Une page peut venir avec ses sous-pages : celles ajoutées plus tard sont proposées à la publication suivante.
- **Fichier** envoie un fichier, ou en copie un depuis le Drive. La copie n’expire pas.
- **Section** ajoute un titre pour regrouper des documents.

Glissez les lignes pour les ranger, ou passez par le menu **…**, qui marche aussi au clavier et sur téléphone. Le même menu donne un autre titre au document dans le portail, le garde hors de la publication, ou le retire du portail.

Pour relier un document, il faut pouvoir le **modifier**. Un [élément personnel](/fr/docs/use/features/personal-items/) ne peut pas être relié.

### Documents d’un autre espace

La liste **Espace** de *Relier des documents* propose vos autres espaces où vous pouvez partager. Pour l’un de leurs documents :

- Il faut pouvoir le **modifier** et avoir le droit **partager** dans son espace. La personne qui publie aussi.
- Les membres de l’espace du portail qui ne peuvent pas le lire n’en voient pas le titre pendant la composition.
- Dans son espace, toute personne qui peut le modifier voit où il est montré et peut l’en retirer aussitôt. Les administrateurs en trouvent la liste dans les paramètres de l’espace, avec les liens publics.
- Les personnes qui publient le portail choisissent qui l’ouvre. Le remettre en ligne ou l’ouvrir à plus de monde demande les mêmes droits sur ces documents.

Un [espace personnel](/fr/docs/use/features/spaces/) reste à part : aucun de ses documents n’entre dans le portail d’un autre espace, et ses portails ne montrent que ses propres documents.

### Ce que voient les visiteurs

| Document | Dans le portail |
|---|---|
| Page | Texte, formules, diagrammes, graphes, images et PDF. Les tableaux de tâches et les agendas sont retirés, les personnes mentionnées restent en texte simple. |
| Projet LaTeX | Son dernier PDF compilé |
| Notebook | Texte, code et sorties enregistrées. Les visiteurs peuvent aussi l’exécuter, si vous l’autorisez. |
| Site HTML | Le site lui-même, dans la page ou en pleine page |
| Présentation | Les diapositives et le diaporama, **sans les notes de l’orateur** ni les éléments de l’espace posés sur une diapositive |
| Entraînement | Utilisable sans compte |
| Fichier | Un aperçu quand le navigateur sait l’afficher, et un téléchargement |

Les auteurs, les commentaires et l’historique ne sont jamais montrés. Un lien vers un document absent du portail devient du texte simple. Une vidéo ou une image hébergée ailleurs ne se charge qu’après un clic.

Les sources d’un projet ne sont pas proposées, sauf si vous cochez **Proposer les sources en téléchargement** dans son menu.

### Laisser les visiteurs exécuter un notebook

Dans le menu d’un notebook Python, **Laisser les visiteurs l’exécuter** est désactivé au départ. Une fois publié, les visiteurs peuvent modifier le code et l’exécuter **dans leur navigateur**. Rien n’est enregistré, ni exécuté sur le serveur. Le premier lancement télécharge Python.

Les autres fichiers du projet (données, modules) deviennent alors lisibles par les visiteurs, car le code en a besoin. La liste de publication dit combien.

Un site ou un notebook s’exécute isolé : son code ne peut pas se servir du compte Looty de la personne qui le lit. Un site qui a besoin du stockage du navigateur (`localStorage`, cookies) ne l’y trouvera pas.

## Apparence

Choisissez un des dix [thèmes](/fr/docs/use/features/themes/), une couleur, un logo, un pied de page, le menu (une arborescence à gauche, ou les sections en haut) et l’accueil : le premier document, une page de votre choix, ou une tuile par section. Le visiteur choisit seulement entre clair et sombre.

### L’accueil en tuiles

Chaque section de premier niveau a sa tuile. Elle montre les documents principaux de la section, sans ce qu’ils contiennent : pour des cours rangés par année, puis par semestre, puis par matière, la tuile d’une année montre ses matières, avec le nom de chaque semestre en intertitre. **Contenu des tuiles** choisit :

- **Premier niveau** : la liste seule.
- **Avec dépliants** : les sous-sections et les documents qui en contiennent d’autres s’ouvrent d’un clic. Une matière se déplie et montre ses chapitres.

Dans l’onglet **Contenu**, le menu **…** d’un élément propose **Afficher sur l’accueil** : décoché, l’élément et ce qu’il contient ne figurent plus sur les tuiles, mais restent dans le menu du portail.

Chaque section a aussi sa **page d’index** : son titre, puis ses documents rangés comme sur sa tuile. On l’ouvre par **Voir les N documents** sur la tuile, par le nom de la section dans le menu, ou par l’onglet de la section quand le menu est en haut.

**Aperçu** montre le portail tel que les visiteurs le verraient, avant de publier.

Si les administrateurs de l’instance l’autorisent, un champ **Feuille de style** ajoute votre propre CSS au thème. Il ne peut rien charger d’un autre site, et ne s’applique jamais à l’écran de mot de passe ou de connexion. Par exemple, `.psite { --accent: teal; }` change la couleur principale.

## Publier

**Publier** liste d’abord ce qui change, ce qui sera montré, et ce qui est laissé de côté avec la raison. Décochez un document pour garder sa version en ligne telle quelle. Rien n’est mis en ligne avant votre confirmation.

Il faut le droit *partager* de l’espace, et pouvoir modifier chaque document (et le partager, s’il vient d’un autre espace). Un document que vous ne pouvez pas modifier est laissé de côté, ou garde sa version en ligne.

Les cinq dernières versions sont gardées : l’onglet **Versions** en remet une en ligne.

Claude ou un autre [outil d’IA relié](/fr/docs/use/features/ai-tools/) peut préparer un portail avec votre accord. Il ne peut que demander la publication : vous voyez cette même liste et décidez.

## Qui peut l’ouvrir

Dans l’onglet **Accès**, choisissez :

- **Toute personne qui a l’adresse.** Elle contient un code secret.
- **L’adresse et un mot de passe**, le même pour tous. Le changer le redemande à tout le monde.
- **Des personnes qui ont un compte** sur votre instance : toutes, ou des personnes et des groupes choisis.

Le changement est immédiat, sans nouvelle publication. Les membres de l’espace qui voient le portail peuvent toujours l’ouvrir.

### Son propre nom de domaine

Un portail peut répondre à sa propre adresse, comme `cours.exemple.fr`. Un administrateur de l’instance [la lui donne](/fr/docs/host/portal-domains/) ; l’onglet **Accès** la montre alors. Rien d’autre de Looty n’y répond.

Cette adresse n’est **pas secrète**. Si le portail n’est pas pour tout le monde, choisissez un mot de passe. Avec des comptes, le domaine renvoie les visiteurs vers l’adresse habituelle, où ils se connectent.

L’ancien lien mène alors les visiteurs au domaine. L’onglet **Accès** permet de l’arrêter, par exemple si des visiteurs sont au milieu d’un entraînement : leur progression ne les suit pas à la nouvelle adresse.

### Moteurs de recherche

Les moteurs de recherche sont priés d’ignorer les portails. Quand toute personne qui a l’adresse peut ouvrir le vôtre, l’onglet **Accès** permet de les laisser l’indexer : tout le monde peut alors le trouver en cherchant. Choisir ensuite un mot de passe ou des comptes désactive ce réglage, mais les résultats peuvent mettre des semaines à disparaître.

## Laisser les visiteurs garder une copie

Dans l’onglet **Accès**, *Copies des visiteurs* est désactivé au départ. Une fois activé, un bouton **Garder une copie** apparaît dans le portail :

- **Télécharger le portail** : une archive avec un sommaire, une page par document et les fichiers. Elle s’ouvre dans un navigateur, sans Looty ni connexion.
- **Lire hors ligne** : le portail reste dans le navigateur du visiteur et s’ouvre à la même adresse sans connexion. Il se met à jour au retour du réseau. Les sites et l’exécution des notebooks demandent une connexion. Si le portail a été coupé ou fermé entre-temps, la copie est effacée.

Une archive téléchargée ne peut pas être reprise.

## Commentaires et contributions

Les deux sont désactivés au départ, dans l’onglet **Messages**. Les visiteurs n’ont pas besoin de compte :

- **Commentaires** : les visiteurs peuvent commenter chaque document. Un commentaire s’affiche seulement après votre accord. Vous pouvez le supprimer à tout moment.
- **Contributions** : un bouton **Envoyer un message** permet aux visiteurs de vous écrire, avec un fichier de 20 Mo au plus. Seules les personnes qui peuvent modifier le portail le lisent. *Ajouter au portail* range le fichier dans son contenu ; il est mis en ligne à la publication suivante.

Vous êtes prévenu quand un premier message arrive. Le nom est celui que le visiteur a saisi : rien ne prouve qui a écrit. Les fichiers viennent d’inconnus : ouvrez-les avec prudence. Ils comptent dans la place des portails de l’espace.

## Visites

L’onglet **Visites** montre les visites par jour et les documents les plus ouverts. Looty ne garde que des nombres, douze mois au plus : ni adresse, ni compte, ni appareil. On ne peut donc pas savoir combien de personnes différentes sont venues. Les visites des personnes qui peuvent modifier le portail ne comptent pas.

## Reprendre la main

- **Donner une date de fin**, dans l’onglet *Accès* : passé ce moment, le portail ne répond plus. Repousser ou retirer la date le rouvre.

- **Retirer un document** : ouvrez-le. *Dans 1 portail*, en haut de la page, montre où il est en ligne et permet de l’en retirer. Toute personne qui peut modifier le document peut le faire, même sans accès au portail. Il disparaît aussitôt, de toutes les versions gardées : revenir à une version antérieure ne le ramène pas.
- **Changer l’adresse** : l’ancienne ne fonctionne plus.
- **Couper le portail** : il ne répond plus, pour tout le monde. Vous pouvez le remettre en ligne à la même adresse.

Un document qui devient personnel, ou qui passe dans un espace personnel, est retiré aussitôt. Un document mis à la corbeille **reste en ligne**, avec un avertissement dans le portail : ranger l’espace ne doit pas casser un site que d’autres utilisent.

## Entraînements et progression

Les visiteurs répondent aux QCM et révisent les fiches sans compte. Leurs réponses et leur progression **restent dans leur navigateur** : personne d’autre ne les voit, et elles ne les suivent pas sur un autre appareil.

## Pour les administrateurs

- Les portails d’un espace se partagent **1 Go**, à part du Drive. Cette place compte les fichiers envoyés et les copies des versions gardées. Les administrateurs de l’espace changent la limite en bas de l’onglet *Contenu* d’un portail.
- Les portails en ligne sont listés avec les liens publics, dans les paramètres de l’espace et de l’instance. Les administrateurs peuvent les y couper. **Montrés ailleurs** liste les documents de l’espace en ligne dans le portail d’un autre espace, et permet de les en retirer.
- Un administrateur de l’instance peut donner à un portail [son propre domaine](/fr/docs/host/portal-domains/).
- **Administration > Instance** peut interdire les portails ouverts sans compte. Ceux qui sont concernés sont coupés aussitôt.
- La même page peut autoriser les **feuilles de style libres**, désactivées au départ. Une feuille de style peut imiter un autre écran : à n’activer que si vous faites confiance aux personnes qui composent des portails.
- Dans la démo, composer et prévisualiser fonctionnent, publier non.
