# 0028 - Portals: a mini-site composed in the workspace tree, served only from a published version

Status: accepted (issue #600). The rule on workspaces was changed by #615: see "Documents from other workspaces".

GLOSSARY: *Portail*, *Page propre*, *Document relié*, *Fichier du portail*, *Version publiée*, *Aperçu de publication*, *Visiteur*.

Context: people want to hand a structured set of documents to others, for example last year's courses to the next class. A public link shows one page, read live, without its sub-pages. A portal has its own structure, pages written for it, documents that already exist in the workspace, and a real site interface for visitors.

Decision: **a portal is an item of the workspace tree, and visitors only ever read a frozen copy of it, made when someone clicks "Publish".**

## Composition

- **In the tree.** A portal sits among pages, as trainings do (ADR 0011). Its own pages are ordinary pages stored under it, so live editing, history, trash and rights already work. The cost: members who can read the workspace's documents see a portal in preparation, unless it is personal.
- **Linked documents** (pages, LaTeX and notebook projects, presentations, trainings) are neither moved nor duplicated. Their place and title in the portal are independent of the workspace. They come from the portal's own workspace, or from another one under stricter rights (#615, see below).
- **Sub-pages**: linking a page is "this page only" or "with its sub-pages". In the second case, sub-pages added later enter at the next publication, listed as new and can be unticked.
- **Projects** show the compiled PDF, the notebook (read-only, unless visitors may run it) or the website. A per-project option, off by default, offers the sources for download.
- **Files** are uploaded to the portal or copied from the Drive. The copy does not expire and goes away with the portal. The portals of a workspace share a storage limit separate from the Drive's: 1 GB by default, set by workspace administrators.
- **Personal items** (ADR 0002) cannot be linked. A portal may be personal while it is prepared, but must be shared with the workspace before publishing, so its administrators can see what goes out. In a personal space, publishing works normally.
- **Duplicating** a portal, in the same workspace only, copies its own pages, appearance and files, and keeps links to the same documents. The copy is unpublished, with a new address and no access settings.

## Rights

- **Compose**: edit right on the portal, like a document.
- **Publish, set the access, renew the address, cut**: the workspace's `share` right as well. Workspace administrators can always cut.
- **Link a document**: edit right on that document, the rule of the public link. **The person who publishes needs it too**: a document they cannot edit is reported and left out, or keeps its online version. Otherwise someone could publish, without knowing it, a document that was never theirs to expose. A document from another workspace also needs the `share` right there, both to link and to publish.

## Publishing

The whole portal is published at once, so its menu and internal links always agree. A preview lists what changed and what will be exposed, and a document can be excluded, in which case it keeps its online version.

The published version holds everything a page needs: text, LaTeX preamble, diagram styles, images, PDF, notebook, presentation, training, files. Nothing is read from the workspace when a visitor opens it. The last 5 versions are kept and can be put back online.

What happens to an online document when its source changes:

| Event | Online |
|---|---|
| Source edited | unchanged until the next publication |
| The person who published it loses access or leaves | stays; another authorised person can update it |
| Source moved to the trash | stays, with a warning in the portal |
| Source made personal, or moved to a personal space | withdrawn at once |
| Source deleted for good, portal in another workspace | withdrawn at once |
| Withdrawn by anyone who can edit the source, even without access to the portal | withdrawn at once |

Everyone who can edit a document sees which portals show it. **A withdrawal applies to every kept version**: going back to an earlier one never brings the document back.

Cutting a portal, or moving it to the trash, closes all its addresses at once. Restored from the trash, it stays offline until published again. Put back online after a cut, it keeps its address unless that was renewed.

## Access

- One mode per portal: secret link, link with a common password, or accounts (the whole instance, or chosen people and instance groups, ADR 0022).
- Workspace members who can see the portal can always open its published version.
- The address is a readable name followed by a secret code (`/p/l2-info-x7Kd9…`). Only the code counts. Renewing it kills the old address.
- The password is stored hashed, with limited attempts. Changing it asks everyone again.
- Portals are not indexed (`noindex`) unless someone chooses it, see below.
- **Every request is checked**: page, image, file and training alike go through one check of the portal's state and access mode, and are served only if they belong to the online version. Knowing an identifier or a file name gives nothing.
- Instance administrators see online portals with the public links, can cut them, and can forbid portals without accounts on the whole instance (allowed by default). Forbidding cuts the ones concerned at once.
- In the demo, composing and previewing work, publishing is refused by the server.

## What the visitor sees

- A link to a document of the portal leads to its place in the portal. A link to any other document becomes plain text.
- Embedded boards and agendas are removed. Mentioned people stay as plain text. Both are reported in the preview.
- Authors, comments and history are never shown. External content (videos…) loads only after a click.
- Trainings are playable without an account. **Progress stays in the visitor's browser, for everyone**, signed in or not. Nobody else sees it, in line with ADR 0009. It does not follow the person to another device.
- Appearance is guided: one of the ten themes, an accent colour, a logo, a home (an own page, or tiles made from the sections: each tile lists the shallowest documents of its section, flat with sub-sections as headings or as folds, and an item can be kept off the tiles while staying in the menu; each section also has an index page with the same list), a menu (tree on the left, or sections at the top; a drawer on phones), a footer text and a "Made with Looty" mention that can be turned off. The visitor only chooses light or dark.

## Documents from other workspaces

Changed by #615. Version 1 only linked documents of the portal's workspace. A portal can now show pages, projects, presentations and trainings of another workspace.

- **Link and publish**: edit right on the document **and** the `share` right in its workspace, for the person who links and again for the person who publishes. A guest of that workspace has no `share` right. Showing more of the document (sub-pages, sources, running a notebook) and duplicating the portal count as linking.
- **Rights lost later**: the online version stays, as for any document, and cannot be updated by that person. But the online version only counts while the portal is online. Putting back a portal that was cut or has ended, going back to a version that shows such a document differently, and opening the portal to more people (access, a later end date, copies, search engines) need the same rights on each document from elsewhere. Cutting, narrowing and withdrawing never do.
- **Nothing said to those who cannot read it**: in every answer (composition, publication preview, visual preview and its search, visits, messages, MCP), a document the person cannot read has no title, no title given in the portal, no type, no workspace. This holds for documents of the portal's own workspace too. The published version still shows its title, since it is public to its visitors. When someone who cannot read it publishes, the real title goes online unchanged.
- **The workspace of origin keeps control**: everyone who can edit the document, guests included, sees which portals show it and in which workspace, and withdraws it at once without any right on the portal. Its administrators have the list with the public links. The secret address is not given to people who cannot see the portal. In the trash, the document can still be withdrawn. Deleted for good, nobody could withdraw it any more, so it leaves the portal.
- **Personal spaces are excluded both ways**: nothing is linked from one, and a portal in one only shows its own documents.
- **A document moved to another workspace** must be linked again: the right was given for the former one. Meanwhile its online version stays, visible to its new administrators.
- **Realtime events**: the workspace of origin receives `PORTAL_SHOWING_UPDATED`, without the portal or the document. The portal's workspace receives the usual event, which only names the portal.
- **Restricted tokens**: an access token limited to some workspaces does not reach a portal that shows documents from outside them. An MCP client never links across workspaces, because an agreement covers one workspace; `read_portal` and `preview_portal` do not describe a document outside the token's workspaces.
- **Rendering**: a document from elsewhere keeps the LaTeX preamble and the diagram styles of its workspace, frozen with it when they differ from the portal's.
- **Storage** counts in the portal's workspace.

Implementation: `portal_nodes.source_workspace` records the workspace the link was allowed for (null: the portal's own). `build.rs` merges the page trees of these workspaces (`Space::for_portal`), decides in `settle` and hides in `conceal`, after the real version is built.

## MCP

This extends ADR 0027 without changing its protocol or its tokens.

- **With an agreement to write**: create a portal, write its own pages, arrange it and link documents, under the person's rights.
- **Publishing**: a client can only ask. The *Accord de publication* shows the ordinary publication preview. Looty publishes what it showed, once, after the person's click.
- **Never**: choosing the access or password, renewing the address, withdrawing a document, going back to an earlier version, cutting or deleting the portal.

## Considered options

- **Pages hidden from the tree, in a separate "Portals" section.** Cleaner sidebar, but rights, history, trash and editing would need a second path.
- **Reading live, like the public link.** No copy to store, but each edit goes out at once, and an image deleted in the workspace breaks the portal.
- **Publishing document by document.** Finer, but the menu and links could point to pages that are not online. Excluding a document covers the need.
- **Edit right alone for a document from another workspace** (#615). Simpler, but members without `share` cannot publish anything of their workspace; a portal elsewhere would be a way round.
- **Approval by an administrator of the workspace of origin** (#615). Safer, but heavier than the public link, which asks for the same two rights. They see the document online and can withdraw it.
- **Read access is enough to link.** Easier, but any reader could expose someone else's work.
- **Withdrawing a trashed document at once.** Safer, but tidying the workspace would silently break a site others rely on. Withdrawing is one explicit click.
- **Keeping progress on the server for signed-in visitors.** Two behaviours for one screen, and answers tied to a frozen copy of the training.

## Consequences

- Copies cost storage. Content unchanged between two versions must be stored once.
- A page can be out of date online without anyone noticing: the portal must show that unpublished changes exist.
- This brings back training without an account, dropped by ADR 0011, but only through a portal.
- The public link of a page stays as it is, and is read live.
- `page.rs`, `public_project.rs` and `file_access.rs` read live tables from a page token. The rendering can be reused; the reading and the access check cannot.

## Implementation

- **A portal is a page with its own view** (`default_view = 'portal'`), like presentations (ADR 0023), with a companion row in `portals`. A separate table, like trainings, could not hold pages under it: rights inherited from the parent, the trash of a whole branch, moves and personal pages all follow `pages.parent_id`. A page never turns into a portal, nor the reverse.
- **Structure**: `portal_nodes` (sections, pages, trainings, files), with its own order and titles. Pages created under the portal from the tree enter it on their own; one that should not go out is hidden, not removed. `target_id` has no foreign key, so a deleted source keeps its place with a warning.
- **One builder** (`portals/build.rs`, `prepare`) serves the publication preview, the publication and the visual preview of the draft. Publishing sends back the fingerprint of what the preview showed: anything different is refused (`portal_changed`).
- **Frozen content is stored by fingerprint** (`portal_contents`, `portal_assets`, `portal_blobs`; bytes in `uploads/portals/<portal>/<hash>`), so an unchanged document costs nothing in the next version.
- **Public identifiers**: each document has a random key per portal (`portal_keys`), stable across versions. Workspace identifiers never leave.
- **One gate**: every visitor route is under `/api/portals/{code}`, behind one middleware (`portals/site.rs`, `gate`) that hands the route the online version. Routes can only look inside that version.
- **Immediate effects are database triggers**: a page or training that becomes personal, a portal moved to the trash or to another workspace. They hold whatever part of the application makes the change. A publication locks its source pages before the portal, the same order as the triggers.
- A portal moved to another workspace loses its versions: their documents came from the former one.
- A withdrawn linked document also leaves the structure; an own page stays there, hidden.

- **MCP** (`portals/client.rs`, tools in `mcp/tools.rs`): the tools call the interface's own functions, so its rights apply. The request to publish stores no content. The agreement page asks for the publication preview of the moment, and the answer carries its fingerprint, so an edit slipped in after the person looked is refused. The secret address is never returned to a client. Since #621, a client can also link a training, choose the look (not the free CSS nor the logo), read the publication preview, and take out a section or a linked document, which stays in the workspace. An own page or an uploaded file can only be hidden: taking it out would lose it.

## Added after the first version

- **End date** (#610): `portal_open` (SQL) is the only definition of "open to visitors", read on every request. No job closes a portal.
- **Visits** (#611): one counter per day and per document, nothing about the visitor, so no number of people. People who can edit the portal are not counted. Kept 365 days.
- **Copies** (#612): one option, off by default, in effect without publishing. The archive is made in the visitor's browser from what they can already read. The offline copy lives in browser caches read by `portal-sw.js`, whose scope is `/p/`: the rest of Looty never goes through it. The server is always asked first, and a refusal erases the copy.
- **HTML websites** (#613, `portals/sites.rs`): files are frozen and served with a CSP `sandbox` that gives them no origin, so their code reaches neither the session nor Looty's answers. Such a frame sends no cookies, so its address carries a signed pass (6 hours) that only says who asks: the account, or the revision of the password already given. The ordinary gate (`admit`) runs again on every file, so a cut, a new password or a removed person takes effect at once.
- **Running notebooks** (#614): one option per notebook, off by default, frozen at publication like the rest because it makes the project's other files readable. Python runs in a Worker inside a frame without an origin (`utils/isolatedWorker.ts`): in an ordinary Worker, someone else's code could act with the account of a signed-in visitor. Only the Python files of the interface allow other origins (CORS).
- **Android** (#617): the app lists and creates portals, and opens the web composition, as it does for presentations.
- **Search engines** (#618, decided by the owner): one option per portal, off by default, only while the mode is "secret link". Leaving that mode clears it, so coming back never exposes the portal again. Only the page's own `robots` tag changes: the API's answers stay `noindex`.
- **Free CSS** (#618): refused unless an instance administrator allows it, because a style sheet can hide or imitate parts of the interface. It is frozen in the version, but read against the setting on every visit, so turning it off removes it at once. It cannot load anything (`@import`, `url()` other than an embedded image, escapes that would hide one), which keeps the rule that external content waits for a click. The password and sign-in screens never receive it, nor does the downloaded archive.
- **Comments and contributions** (#618, `portals/messages.rs`): two options, off by default, in effect without publishing. A comment is tied to a document's public key and shows once someone who composes the portal approves it. A contribution (message, or a file of 20 MB at most) is read by those people only; an accepted file joins the structure and follows the ordinary publication. Of the visitor, only the name they typed is kept. Their address limits sending (5 per quarter of an hour) and is forgotten within a day. A portal stops receiving at 200 waiting messages, and files count in the portal storage.
- **A domain per portal** (#616, `portals/domain.rs`), given by an instance administrator. Its address is not secret: the interface says so before saving and next to the address.
  - *Only the portal answers.* `domain::guard` runs before the session and every route. It reads all announced hosts (`Host`, `X-Forwarded-Host`); one portal domain among them is enough to close the rest, so a forged header can only close. It drops the session cookie and any token, and lets through `/api/portals/domain/…` alone. The interface's server does the same for pages (`server/plugins/portalDomain.ts`), and passes the host on to the live services, which it reaches by internal names.
  - *The secret code stays secret.* `domain` stands for it in every address given there, so taking the domain back makes the portal secret again. One exception: in accounts mode the refusal gives the usual address, code included, since that is where the session is and the code opens nothing by itself.
  - *Nobody is signed in there*, members included: a session shared with the instance would expose it to a page meant for strangers. Hence accounts go to the usual address, and members count as visitors.
  - *A domain without a portal stays closed* (`portal_domains.portal_id` null): its DNS often outlives it, and it would otherwise show the whole of Looty. An administrator forgets it explicitly.
  - *The instance's own address always wins*: `BASE_URL`, `INTEGRATIONS_BASE_URL` and the address in use when saving are refused, and the first two are never treated as a portal, even if the table says so.
  - *Giving a domain checks no right on documents of other workspaces*, unlike opening the access wider (#615): it changes neither the mode nor who may enter. The instance administrator answers for the address no longer being secret, and the screen says so before saving.
  - *The usual address leads visitors to the domain*, at the same document: `portals.domain_redirect`, on by default. Not in accounts mode, where the domain leads here, nor for people who can see the portal in its workspace, since they are signed in here only. It starts once a visit has come through the domain (`portal_domains.seen_at`): before, the DNS or the proxy may not be ready, and it would close the portal. The browser follows it, from the API's answer, so the usual address stays valid if the domain is taken back. The cost, stated next to the option: training progress and offline copies belong to an address and do not follow.
  - *Search engines*: still off by default. An indexed portal names its domain as its canonical address at both places. On the domain, `noindex` is also a header, for engines that do not run scripts.
  - *Not chosen*: refusing every unknown host (installations are reached by local names, addresses and internal aliases), and having Looty ask for certificates (the reverse proxy already does it).
