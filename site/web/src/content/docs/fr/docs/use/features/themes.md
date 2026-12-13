---
title: "Thèmes"
seoTitle: "Thèmes Looty : dix thèmes clairs et sombres, accent"
description: "Thèmes de Looty : dix thèmes en clair et en sombre, couleur d’accent, choix par personne, espace ou instance avec LOOTY_DEFAULT_THEME."
---

Looty est livré avec **dix thèmes**, chacun en version claire et sombre : Nocturne (par défaut), Sumi, Grille, Métro, Cocon, Riso, Surligneur, Départs, Tampon et Graphite. Un thème change la typographie, les couleurs, la densité et un petit geste (un sceau, un tampon, une date qui bascule) ; les écrans, les raccourcis et les contrôles restent les mêmes. Voyez-les dans la [galerie des thèmes](/fr/themes/).

En plus du thème, vous pouvez choisir une **couleur d’accent** : celle du thème, l’indigo Looty, orange, bleu, vert, jaune ou noir.

## Qui choisit quoi

Le choix le plus proche l’emporte :

1. **Vous**, dans vos préférences (Apparence), pour l’espace où vous êtes. Les autres membres gardent le leur.
2. **L’espace** : un administrateur règle, dans les paramètres de l’espace, le thème et la couleur proposés à tous les membres.
3. **L’instance** : la personne qui héberge Looty fixe le défaut de tout le monde avec `LOOTY_DEFAULT_THEME` et `LOOTY_DEFAULT_ACCENT`.
4. Sans aucun choix, **Nocturne** avec l’accent indigo Looty.

Le clair ou le sombre suit l’appareil (`system`) tant que la personne n’a pas choisi. L’hébergeur peut changer ce point de départ avec `LOOTY_DEFAULT_THEME_MODE` (`system`, `light` ou `dark`).

Une valeur inconnue dans ces variables revient à la valeur intégrée et est signalée au démarrage ; tous les thèmes restent disponibles quel que soit le défaut. Toutes les variables sont listées dans la [référence de l’environnement](/fr/docs/reference/environment/).

## Polices

Les polices sont livrées avec Looty, rien n’est demandé à un service de polices.
