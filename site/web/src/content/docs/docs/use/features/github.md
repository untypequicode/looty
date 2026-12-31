---
title: "GitHub issues"
seoTitle: "Follow GitHub issues on a Looty board"
description: "Link a Looty board to a GitHub repository: issues become tasks, and creating, closing and reopening them is done in each member's own name."
---

A board can follow one or several **GitHub repositories**: their open issues become tasks, and new ones arrive on their own. Completing a task closes the issue, reopening it reopens the issue, always **in the name of the person who did it**.

| Edited on GitHub | Follows in both directions | Stays in Looty |
|---|---|---|
| Description | Title, open or closed, repository labels, people assigned, parent issue | Column, dates, priority, comments you do not send |

Pull requests are not imported.

## Set up the instance (administrator)

*Administration > Services & storage > GitHub* shows what is left to do.

1. **Create the app.** Looty prepares it and you confirm on GitHub, for your account or an organization. Nothing to copy.
2. **Install it** on the repositories Looty may follow. For an organization, an owner may have to accept.
3. **Connect your own GitHub account.**
4. **Create a board** from a repository.

Looty only asks for access to issues, never to code.

GitHub announces changes to `https://your-address/api/hooks/github` (`/api/github/webhook` for an app created before 0.123.0). If you filter access to Looty with a proxy, [let this address through](/docs/host/install/#addresses-called-by-other-services). Without it, Looty checks for changes every five minutes. *Administration > Health & statistics > Diagnostic* reports a problem with the app or with these messages.

For an app created before Looty sent people back after installation, add `https://your-address/api/github/installed` as the *Setup URL* in the app's settings on GitHub, and tick *Redirect on update*. An app created by an earlier version may also lack events, such as *Sub issues* or *Issue comment*: *Administration > Services & storage > GitHub* says which ones to tick and links to the page. Without them, these changes arrive with the next hourly check.

## Create or link a board (workspace administrator)

- **New board**: choose *GitHub repository* among the templates. The board is named after the repository, with the columns *To triage, To do, In progress, In review, Done*.
- **Existing board**: in *Board settings > Extensions*, turn on **GitHub**, then choose the column for open issues and the one for closed issues.

You need write access to the repository on GitHub. An optional label limits the import to the issues that carry it. If the repository is private, everyone who can see the board will see its issues.

A repository is missing from the list? The app is not installed on it. A fork has its issues disabled by default: enable them in its settings on GitHub.

### Several repositories on one board

In *Board settings > Extensions*, under GitHub, choose *Add a repository*. Each repository has its own label filter and its own column for open issues; the column for closed issues is shared. Cards then show the repository's name before the issue number, and Looty asks which repository to use when you create an issue. A label with the same name in two repositories appears once on the board.

Unlinking a repository keeps its tasks, as ordinary ones, and does not affect the others. Turning the GitHub extension off unlinks them all.

### Follow a public repository that is not yours

When choosing the repository, pick *Public repository* and paste its address. You need no rights on it and the app does not have to be installed there; it only has to be installed on at least one repository, one of yours for example. A private repository cannot be followed.

- Looty checks for changes about every five minutes.
- Completing, renaming, labelling or assigning a task **stays in Looty**: you can move it to review or complete it without waiting. When the issue is closed or reopened on GitHub, the task follows. The banner of the task shows the state of the issue.
- To **create an issue or reply**, add a *personal token* in *Settings > Connections > Mail and GitHub*. On GitHub, create a classic token with the `public_repo` scope only, from the account connected to Looty. This scope also allows changing the code of your public repositories: GitHub has no narrower one. Looty stores the token encrypted and only uses it for these two actions.

Some organizations refuse classic tokens: Looty then says so when you publish.

## Create an issue from a task

Adding a task to a linked board sends nothing to GitHub. To publish one, open it and choose *Create the issue*, or turn on *Issue in …* when you create the task, also when adding it from a column. You need the right to edit boards and a connected GitHub account.

If most tasks of the board should become issues, a workspace administrator can choose a repository in the board settings, *Extensions* tab, under GitHub: *New tasks*. The issue is then ticked in advance for people whose GitHub account is connected, and each of them can untick it. It never is for a personal or repeated task, nor in the column of closed issues. With the issue ticked, only <kbd>Enter</kbd> creates the task: leaving the field publishes nothing. When you paste several lines, Looty asks before creating several issues.

The issue gets the title, the description, the repository's labels and the people assigned. Images and comments stay in Looty. The description is then edited on GitHub. If the repository is public, anyone can read the issue and see the GitHub accounts of the people assigned.

Tasks that are personal, repeated, validated per person or already done cannot become issues.

## Find an issue and start a branch

The search of the board accepts an issue number: `142`, `#142` or `site#142`. At the top of a linked task, a banner leads to the issue. Its *Branch* button, or the <kbd>B</kbd> key, copies a branch name such as `142-mobile-menu-open`.

## Rename an issue

Change the title of the task: the issue is renamed in your name. If GitHub refuses, the task keeps its title.

## Sub-issues

The sub-issues of GitHub are filed under their parent on the board, at any depth. They keep their own card and their own column, with the name of the parent above the title.

Change the *Parent task* of a linked task and the issue follows on GitHub, in your name. Sub-tasks added in Looty stay there, unless you turn on *Issue in …* next to the new title or choose *Create the issue* later. The new issue is then filed under the one of the parent task.

A parent issue that is not on the board is shown as a link. Moving or deleting a task leaves the issues filed under it where they are.

## Labels and people

All the labels of the repository are offered on the board, with their colour. Add or remove one on a linked task and the issue follows, in your name. Labels that exist only in Looty are listed separately and are never sent.

Assigning someone works the same way, if that person has **connected their GitHub account** to Looty and has access to the repository. An assignment made on GitHub shows on the task when the account belongs to a member of the workspace. Groups stay in Looty.

If GitHub refuses, or if you have not connected your account, the change stays in Looty and a message says why. Tasks linked before this feature keep their people as they were: only later changes follow.

## Comments

The comments of the issue show in the *Activity* of the task, with their author and a *GitHub* link. New ones notify the people assigned to the task and the members mentioned who connected their GitHub account, except those written by bots. They are edited and deleted on GitHub.

Your own comments stay in Looty as long as *Team* is selected above the text. To answer on the issue, choose *GitHub issue*, then *Publish on GitHub*: the message is published in your name. The choice goes back to *Team* after each message. A member you mention is mentioned on GitHub too if they connected their account; otherwise only their name is sent. A reply cannot contain an image stored in Looty.

After an update or a new link, older comments arrive little by little, without notifying anyone.

## Close and reopen issues (everyone)

Connect your GitHub account once, from the banner on the board or from *Settings > Connections > Mail and GitHub*. If you try to complete a task before that, Looty offers to connect, then to resume the action when you return.

You also need the right to close the issue on GitHub. In the desktop app, connect from your browser: the connection then applies everywhere.
