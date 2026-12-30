---
title: "Portals: a small website from your workspace"
seoTitle: "Publish a small website from your Looty workspace"
description: "Gather pages, projects, slides, trainings and files from a Looty workspace into a tidy website, and share it by link, with a password or with chosen accounts."
---

A **portal** is a small website made from a workspace: a home page written for it, documents that already exist, and files, in the order you choose. For example, last year's courses handed over to the next class, sorted by semester and subject.

Visitors read a **frozen copy**, made when you click *Publish*. Whatever happens in the workspace afterwards stays there until you publish again.

## Create a portal

In the documents, choose **New > Portal**. It takes its place in the tree, like a page. In the **Content** tab:

- **New page** writes a page for the portal, such as a welcome page. It is an ordinary page stored under the portal: several people can write it, and it has a history. A page created under the portal from the sidebar joins it too.
- **Link a document** picks pages, projects, presentations or trainings of the workspace, or [of another one](#documents-from-another-workspace). They are neither moved nor duplicated. A page can bring its sub-pages: those added later are offered at the next publication.
- **File** uploads a file, or copies one from the Drive. The copy does not expire.
- **Section** adds a heading to group documents.

Drag the rows to arrange them, or use the **…** menu, which also works with the keyboard and on a phone. The same menu gives a document another title in the portal, keeps it out of the publication, or removes it from the portal.

To link a document, you must be able to **edit** it. A [personal item](/docs/use/features/personal-items/) cannot be linked.

### Documents from another workspace

The **Workspace** list of *Link documents* offers your other workspaces where you may share. For one of their documents:

- You need to **edit** it and to have the **share** right in its workspace. So does the person who publishes.
- Members of the portal's workspace who cannot read it do not see its title while composing.
- In its workspace, everyone who can edit it sees where it is shown and can withdraw it at once. Administrators find the list in the workspace settings, with the public links.
- The people who publish the portal choose who opens it. Putting it back online or opening it to more people needs the same rights on these documents.

A [personal space](/docs/use/features/spaces/) stays apart: none of its documents goes into another workspace's portal, and its portals only show its own documents.

### What visitors see

| Document | In the portal |
|---|---|
| Page | Text, formulas, diagrams, graphs, images and PDFs. Task boards and agendas are removed, people mentioned stay as plain text. |
| LaTeX project | Its last compiled PDF |
| Notebook | Text, code and saved outputs. Visitors can also run it, if you allow it. |
| HTML website | The website itself, in the page or in full page |
| Presentation | The slides and the slide show, **without the speaker notes** nor the workspace items placed on a slide |
| Training | Playable without an account |
| File | A preview when the browser can show it, and a download |

Authors, comments and history are never shown. A link to a document that is not in the portal becomes plain text. A video or an image hosted elsewhere loads only after a click.

A project's sources are not offered, unless you turn on **Offer the sources for download** in its menu.

### Let visitors run a notebook

In a Python notebook's menu, **Let visitors run it** is off at first. Once published, visitors can change the code and run it **in their browser**. Nothing is saved, nor run on the server. The first run downloads Python.

The project's other files (data, modules) then become readable by visitors, because the code needs them. The publication list says how many.

A website or a notebook runs isolated: its code cannot use the Looty account of the person reading it. A website that needs the browser's storage (`localStorage`, cookies) will not find it there.

## Appearance

Choose one of the ten [themes](/docs/use/features/themes/), a colour, a logo, a footer, the menu (a tree on the left, or the sections at the top) and the home page: the first document, a page of your choice, or one tile per section. Visitors only choose between light and dark.

### Tiles on the home page

Each top-level section has its tile. It shows the main documents of the section, without what they hold: for courses arranged by year, then term, then subject, a year's tile shows its subjects, with each term's name as a heading. **Tile content** chooses:

- **Top level**: the list alone.
- **With folds**: sub-sections and documents that hold others open with a click. A subject unfolds to show its chapters.

In the **Content** tab, the **…** menu of an item offers **Show on the home page**: unticked, the item and what it holds leave the tiles, but stay in the portal's menu.

Each section also has its **index page**: its title, then its documents arranged as on its tile. Visitors open it with **See all N documents** on the tile, with the section's name in the menu, or with the section's tab when the menu is at the top.

**Preview** shows the portal as visitors would see it, before publishing.

If the instance's administrators allow it, a **Style sheet** field adds your own CSS to the theme. It cannot load anything from another site, and it never applies to the password or sign-in screen. For example, `.psite { --accent: teal; }` changes the accent colour.

## Publish

**Publish** first lists what changes, what will be shown, and what is left out and why. Untick a document to keep its online version as it is. Nothing goes online before you confirm.

You need the workspace's *share* right, and the right to edit each document (and to share it, if it comes from another workspace). A document you cannot edit is left out, or keeps its online version.

The last five versions are kept: the **Versions** tab puts one of them back online.

Claude or another [connected AI tool](/docs/use/features/ai-tools/) can prepare a portal with your agreement. It can only ask to publish: you see this same list and decide.

## Who can open it

In the **Access** tab, choose:

- **Anyone with the address.** It contains a secret code.
- **The address and a password**, the same for everyone. Changing it asks everyone again.
- **People with an account** on your instance: all of them, or chosen people and groups.

A change takes effect at once, without publishing again. Workspace members who can see the portal can always open it.

### Its own domain name

A portal can answer at its own address, such as `courses.example.org`. An instance administrator [gives it](/docs/host/portal-domains/); the **Access** tab then shows it. Nothing else of Looty answers there.

This address is **not secret**. If the portal is not meant for everyone, choose a password. With accounts, the domain sends visitors to the usual address, where they sign in.

The old link then leads visitors to the domain. The **Access** tab can turn this off, for example if visitors are in the middle of a training: their progress does not follow them to the new address.

### Search engines

Search engines are asked to ignore portals. When anyone with the address can open yours, the **Access** tab can let them index it: anyone can then find it by searching. Choosing a password or accounts later turns this off, but results can take weeks to disappear.

## Let visitors keep a copy

In the **Access** tab, *Visitor copies* is off at first. Once turned on, a **Keep a copy** button appears in the portal:

- **Download the portal**: an archive with a table of contents, one page per document and the files. It opens in a browser, without Looty or a connection.
- **Read offline**: the portal stays in the visitor's browser and opens at the same address without a connection. It updates when the network is back. Websites and running notebooks need a connection. If the portal was taken offline or closed in the meantime, the copy is erased.

A downloaded archive cannot be taken back.

## Comments and contributions

Both are off at first, in the **Messages** tab. Visitors need no account:

- **Comments**: visitors can comment on each document. A comment only shows after you approve it. You can delete it at any time.
- **Contributions**: a **Send a message** button lets visitors send you a message, with a file of 20 MB at most. Only people who can edit the portal can read it. *Add to the portal* puts the file in its content; it goes online at the next publication.

You are told when a first message arrives. The name is whatever the visitor typed: nothing proves who wrote. Files come from strangers, so open them with care. They count in the workspace's portal storage.

## Visits

The **Visits** tab shows visits per day and the most opened documents. Looty only keeps numbers, for twelve months at most: no address, account or device. So there is no way to know how many different people came. Visits by people who can edit the portal do not count.

## Take something back

- **Set an end date**, in the *Access* tab: after that time, the portal stops answering. Moving or removing the date opens it again.

- **Withdraw a document**: open it. *In 1 portal* at the top of the page shows where it is online, and withdraws it. Everyone who can edit the document can do so, even without access to the portal. It disappears at once, from every version kept: going back to an earlier version does not bring it back.
- **Change the address**: the old one stops working.
- **Take the portal offline**: it stops answering, for everyone. You can put it back online at the same address.

A document that becomes personal, or moves to a personal space, is withdrawn at once. A document sent to the trash **stays online**, with a warning in the portal, so that tidying the workspace does not break a site others use.

## Trainings and progress

Visitors answer quizzes and review cards without an account. Their answers and progress **stay in their browser**: nobody else sees them, and they do not follow them to another device.

## For administrators

- The portals of a workspace share **1 GB**, separate from the Drive. It covers uploaded files and the copies in the versions kept. Workspace administrators change the limit at the bottom of a portal's *Content* tab.
- Portals online are listed with the public links, in the workspace and instance settings. Administrators can take them offline there. **Shown elsewhere** lists the workspace's documents online in the portal of another workspace, and withdraws them.
- An instance administrator can give a portal [its own domain](/docs/host/portal-domains/).
- **Administration > Instance** can forbid portals open without an account. Those concerned are taken offline at once.
- The same page can allow **free style sheets**, off at first. A style sheet can imitate another screen: turn it on only if you trust the people who compose portals.
- In the demo, composing and previewing work, publishing does not.
