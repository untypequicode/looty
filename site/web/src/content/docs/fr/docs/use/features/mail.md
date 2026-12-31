---
title: "Mail"
seoTitle: "Mail dans Looty : lire et écrire ses e-mails"
description: "Lire et écrire vos e-mails dans Looty, à côté des tâches, documents et agenda : connexion de votre boîte mail, mots de passe chiffrés sur l’instance."
---

Looty peut afficher votre boîte mail à côté de vos tâches, documents et agenda, pour ne pas avoir à changer d’app.

Connectez votre boîte avec les informations de votre fournisseur de messagerie. Les mots de passe sont stockés chiffrés sur l’instance. Votre administrateur décide si l’instance envoie aussi des e-mails de notification (voir [e-mails côté hébergement](/fr/docs/host/services/)).

## Créer une tâche depuis un mail

Ouvrez un message et choisissez **Créer une tâche**. Le formulaire habituel s’ouvre avec l’objet, le texte et la liste des pièces jointes : choisissez le tableau, la colonne et une échéance, décochez les fichiers inutiles, puis créez. Rien n’est créé avant.

## Écrire à Looty

Si votre administrateur a configuré la boîte de Looty, vous pouvez aussi lui envoyer ou lui transférer un mail, depuis n’importe quelle application :

- **Vers un tableau** : une personne qui gère les tableaux active d’abord **Tâches par mail** dans *Paramètres du tableau > Extensions*. Ensuite, dans le menu du tableau, choisissez **Copier l’adresse mail**. Elle ressemble à `looty+site@example.com` et ne change jamais, même si le tableau est renommé.
- **Vers l’adresse simple de Looty** : la tâche va dans votre tableau par défaut, au départ « À trier » dans votre espace perso. Il se change dans **Paramètres → Connexions → Mail et GitHub**.

Pour retrouver l’adresse simple, ouvrez **Tâches par mail** dans la page Mail. Enregistrez dans vos contacts celles qui vous servent souvent.

L’objet devient le titre, le texte la description, et les pièces jointes sont copiées sur la tâche. Si quelque chose n’a pas pu être repris, comme les images du texte, l’activité de la tâche le dit. Au même endroit, **Voir le mail d’origine** vous montre le message entier tant que l’instance le conserve (30 jours par défaut). Vous seul pouvez l’ouvrir.

Looty reconnaît l’adresse de votre compte une fois qu’elle est confirmée. Si elle ne l’est pas, **Tâches par mail** l’indique et vous envoie un lien. Pour écrire depuis une autre, ajoutez-la dans **Paramètres → Connexions → Mail et GitHub** et ouvrez le lien reçu.

### Mails à confirmer

N’importe qui peut écrire votre adresse dans le champ « De ». Quand la signature du serveur de messagerie ne prouve pas qu’un message vient de vous, Looty ne crée pas la tâche : le message attend en haut de votre boîte de réception, où vous créez la tâche ou l’ignorez. Sans réponse, il quitte la liste après 14 jours.

Si tous vos mails passent par là, votre messagerie ne signe pas ses envois (DKIM) avec le domaine de votre adresse. Écrivez depuis une autre adresse, ou demandez à la personne qui gère votre messagerie d’activer cette signature.

### Mon mail n’est pas devenu une tâche

Looty relève sa boîte chaque minute. Ensuite, vérifiez dans l’ordre :

1. **Votre boîte de réception Looty** : le mail attend peut-être votre confirmation.
2. **Votre tableau par défaut** : la tâche y arrive quand l’adresse ne mène pas à un tableau où vous pouvez en créer.
3. **L’adresse d’envoi** : elle doit figurer dans **Paramètres → Connexions → Mail et GitHub**. Looty ne répond pas aux adresses inconnues. Une fois l’adresse confirmée, envoyez de nouveau votre mail.
4. **Le message** : les réponses automatiques, les envois en masse et les messages de plus de 35 Mo sont écartés. Au plus 20 pièces jointes sont copiées ; les autres sont citées sur la tâche.

Sinon, votre administrateur voit la raison dans la liste des mails refusés.
