---
title: "Issues GitHub"
seoTitle: "Suivre les issues GitHub dans un tableau Looty"
description: "Reliez un tableau Looty à un dépôt GitHub : les issues deviennent des tâches, créées, fermées et rouvertes au nom de chacun."
---

Un tableau peut suivre un ou plusieurs **dépôts GitHub** : leurs issues ouvertes deviennent des tâches, et les nouvelles arrivent d’elles-mêmes. Terminer une tâche ferme l’issue, la rouvrir rouvre l’issue, toujours **au nom de la personne qui l’a fait**.

| Se modifie sur GitHub | Suit dans les deux sens | Reste dans Looty |
|---|---|---|
| Description | Titre, ouverte ou fermée, étiquettes du dépôt, personnes assignées, issue parente | Colonne, dates, priorité, commentaires que vous n’envoyez pas |

Les pull requests ne sont pas importées.

## Configurer l’instance (administrateur)

*Administration > GitHub* indique ce qu’il reste à faire.

1. **Créer l’application.** Looty la prépare et vous confirmez sur GitHub, pour votre compte ou une organisation. Rien à recopier.
2. **L’installer** sur les dépôts que Looty pourra suivre. Pour une organisation, un propriétaire doit parfois accepter.
3. **Connecter votre propre compte GitHub.**
4. **Créer un tableau** depuis un dépôt.

Looty ne demande accès qu’aux issues, jamais au code.

GitHub annonce les changements à `https://votre-adresse/api/github/webhook`. Si un proxy filtre l’accès à Looty, laissez passer cette adresse. Sans elle, Looty relève les changements toutes les cinq minutes. *Administration > Diagnostic* signale un problème avec l’application ou avec ces messages.

Pour une application créée avant que Looty ne ramène les personnes après l’installation, ajoutez `https://votre-adresse/api/github/installed` comme *Setup URL* dans les réglages de l’application sur GitHub, et cochez *Redirect on update*. Il peut aussi manquer des événements à une application créée par une version précédente, comme *Sub issues* ou *Issue comment* : *Administration > GitHub* indique lesquels cocher et mène à la page. Sans eux, ces changements arrivent avec le relevé suivant, toutes les heures.

## Créer ou relier un tableau (administrateur de l’espace)

- **Nouveau tableau** : choisissez *Dépôt GitHub* parmi les modèles. Le tableau prend le nom du dépôt, avec les colonnes *À trier, À faire, En cours, En revue, Terminé*.
- **Tableau existant** : *Paramètres du tableau > GitHub*, puis choisissez la colonne des issues ouvertes et celle des issues fermées.

Il faut pouvoir écrire dans le dépôt sur GitHub. Une étiquette facultative limite l’import aux issues qui la portent. Si le dépôt est privé, toutes les personnes qui voient le tableau verront ses issues.

Un dépôt manque dans la liste ? L’application n’y est pas installée. Un fork a ses issues désactivées par défaut : activez-les dans ses réglages sur GitHub.

### Plusieurs dépôts sur un tableau

Dans *Paramètres du tableau > GitHub*, choisissez *Ajouter un dépôt*. Chaque dépôt a son propre filtre par étiquette et sa propre colonne d’issues ouvertes ; la colonne des issues fermées est commune. Les cartes affichent alors le nom du dépôt devant le numéro de l’issue, et Looty demande quel dépôt utiliser quand vous créez une issue. Une étiquette de même nom dans deux dépôts n’apparaît qu’une fois.

Délier un dépôt garde ses tâches, qui deviennent ordinaires, et ne touche pas aux autres.

## Créer une issue depuis une tâche

Ajouter une tâche à un tableau relié n’envoie rien sur GitHub. Pour en publier une, ouvrez-la et choisissez *Créer l’issue*, ou activez *Issue GitHub* en créant la tâche. Il faut pouvoir modifier les tableaux et avoir connecté son compte GitHub.

L’issue reçoit le titre, la description, les étiquettes du dépôt et les personnes assignées. Les images et les commentaires restent dans Looty. La description se modifie ensuite sur GitHub. Si le dépôt est public, tout le monde peut lire l’issue et voir le compte GitHub des personnes assignées.

Une tâche personnelle, répétée, validée par personne ou déjà terminée ne peut pas devenir une issue.

## Renommer une issue

Changez le titre de la tâche : l’issue est renommée à votre nom. Si GitHub refuse, la tâche garde son titre.

## Sous-issues

Les sous-issues de GitHub se rangent sous leur parente dans le tableau, à tous les niveaux. Elles gardent leur propre carte et leur propre colonne, avec le nom de la parente au-dessus du titre.

Changez la *Tâche parente* d’une tâche liée : l’issue suit sur GitHub, à votre nom. Les sous-tâches ajoutées dans Looty y restent, sauf si vous activez *Issue GitHub* à côté du nouveau titre ou choisissez *Créer l’issue* plus tard. La nouvelle issue se range alors sous celle de la tâche parente.

Une issue parente absente du tableau est indiquée par un lien. Déplacer ou supprimer une tâche laisse en place les issues rangées dessous.

## Étiquettes et personnes

Toutes les étiquettes du dépôt sont proposées dans le tableau, avec leur couleur. Ajoutez-en ou retirez-en une sur une tâche liée : l’issue suit, à votre nom. Celles qui n’existent que dans Looty sont listées à part et ne sont jamais envoyées.

Assigner quelqu’un marche de la même façon, si cette personne a **connecté son compte GitHub** à Looty et a accès au dépôt. Une assignation faite sur GitHub apparaît sur la tâche quand le compte est celui d’un membre de l’espace. Les groupes restent dans Looty.

Si GitHub refuse, ou si vous n’avez pas connecté votre compte, le changement reste dans Looty et un message dit pourquoi. Les tâches liées avant cette fonction gardent leurs personnes telles quelles : seuls les changements suivants sont reportés.

## Commentaires

Les commentaires de l’issue s’affichent dans l’*Activité* de la tâche, avec leur auteur et un lien *GitHub*. Les nouveaux préviennent les personnes assignées à la tâche et les membres mentionnés qui ont connecté leur compte GitHub, sauf ceux des robots. Ils se modifient et se suppriment sur GitHub.

Vos propres commentaires restent dans Looty : *Commenter* n’envoie rien sur GitHub. Pour répondre sur l’issue, écrivez votre texte puis choisissez *Répondre sur GitHub* : il est publié à votre nom. Un membre que vous mentionnez l’est aussi sur GitHub s’il a connecté son compte ; sinon, seul son nom est envoyé. Une réponse ne peut pas contenir d’image stockée dans Looty.

Après une mise à jour ou une nouvelle liaison, les anciens commentaires arrivent peu à peu, sans prévenir personne.

## Fermer et rouvrir des issues (tout le monde)

Connectez votre compte GitHub une fois, depuis le bandeau du tableau ou depuis *Paramètres > Sécurité*. Si vous terminez une tâche avant cela, Looty propose de vous connecter, puis de reprendre l’action à votre retour.

Il faut aussi avoir le droit de fermer l’issue sur GitHub. Dans l’app de bureau, connectez-vous depuis votre navigateur : la connexion vaut ensuite partout.
