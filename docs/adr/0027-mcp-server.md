# 0027 - MCP server: a dedicated token that reads, and writes only during a temporary agreement

Status: accepted (issue #598, `backend/src/mcp/`)

GLOSSARY: *Client MCP*, *Jeton MCP*, *Accord d'écriture*, *Accord de publication*.

Context: people want Claude Code, claude.ai or an editor to read Looty and act there in their name. MCP (Model Context Protocol) is the standard for that, so each instance will expose `/api/mcp`. The danger is the one of ADR 0010: a page can hide an instruction that the model follows. ADR 0010 answers with a grant per page and per conversation, but an MCP client has no Looty conversation, and Looty does not control its other tools.

Decision: **an MCP client reads with a dedicated token, and writes only while the person has agreed to it, in one workspace and for a limited time.**

## Dedicated token

A token with the scope `mcp` opens `/api/mcp` and nothing else, and an ordinary access token (`api`, ADR 0014) is refused there. A write `api` token can delete tasks, trash pages and change their shares. Handed to an MCP client, it would make the limits of the tools meaningless.

- One token per client, named by the person. An agreement given to one client is worth nothing for another.
- Workspaces are chosen at creation: none ticked in advance, at least one required, no "all workspaces". A workspace joined later is not included. The personal space is in the list like the others.
- Personal items kept in shared workspaces (ADR 0002) are left out unless a separate box, unticked, is ticked. What a client reads leaves for its provider.
- Expiry is 90 days by default, adjustable, "no expiry" included. The token can be revoked at any time.
- A token never exceeds the person's rights, checked on every call.

`token_guard.rs` only handles `api` tokens and deduces the workspace from the URL. Here it is in the arguments, so the MCP route checks the token, its workspaces and personal items itself, in one place that every tool goes through. A guessed identifier outside the token answers "not found", and lists and search are filtered.

## Agreement to write

A new token only reads. When a write tool is called without an agreement, the server refuses and returns a link. The person opens it, signed in to Looty, sees the client, the workspace and the duration (15 minutes to 24 hours, 1 hour by default), and accepts or refuses. The client then tries again with the same token: there is nothing to copy.

- An agreement covers one token and one workspace, for every write tool. Rights are checked again on each write.
- A request exists only if the person could write there themselves, and there is at most one pending per token and workspace.
- Settings list pending requests and live agreements, with a button to stop one at once.
- Only the token's owner can accept, from a browser session. **No token may reach that route**, `api` tokens included (`never_for_tokens`): an agent holding one would otherwise approve itself.

## Tools

- Read: workspaces, search, pages (as Markdown, one or twenty at a time, with their images, and the text of their PDFs and drawings), tasks, boards, events, projects. An SVG can be drawn as PNG on the server (`resvg`), and so can an Excalidraw drawing, through a simplified SVG (`mcp/scene.rs`): the exact rendering only exists in the browser, but handwriting cannot be told in words. Only images embedded in it (`data:`) are loaded: the library's default would open any file path the drawing names, private uploads of other people included.
- Write: create a page or a hierarchy of pages, append to it, correct or rewrite it, add an image to it, rename it, move it to the trash; create a project, write its files, compile a LaTeX project; create, change and move a task; create an event; create a portal, arrange it and choose its look (ADR 0028); create a training.
- Never: deleting for good, permissions, administration, mail, Moodle, Drive files, someone's answers to a training.

**Correcting and trashing were added at the owner's request (#620).** The first version could only append, which made a client unable to fix its own mistakes. What protects the person is that everything can be undone:

- A correction names an exact passage that must appear once. Only the blocks it touches are rewritten. A block or mark Markdown cannot carry (image, embed, board, colour, comment) is refused rather than lost, and rewriting a whole page is refused if it holds one.
- A page goes to the trash only: refused when the workspace has no trash, or when a page under it is out of the token's reach.
- Project files have no history of their own. Before a client replaces or removes one, its content goes to `project_file_versions` (30 days, 20 per file), restored from the project's menu. Folders and uploaded files, which have no such copy, cannot be removed.
- A project file has a single Yjs history, from its first opening to its removal (#651). Replacing its content (client, restored version, upload, API) is a change in that history (`project_live.rs`), which the collaboration server merges into the open document. A new history would be added to the one each open tab keeps, and double the text. What is being typed is saved first, so a full write replaces it and the kept version holds it; what is typed during the write, or in a tab that is offline, is added to the new content.
- A project read live outside Looty (published website, page with a public link) is refused: each save would be a publication.

Writing to a page goes through the Yjs state with a revision taken first, like the assistant (`apply_change`). The revision is subject to the usual pruning: all are kept for 7 days, then one per day, then one per week. The history, the activity and the revision show "Ethan, via Claude", using the token's name, which stays readable after the token is deleted.

**Every tool declares its level: read, write or publish.** A tool without a level cannot be registered, and the level decides which check runs. Later features add tools without touching the token or the agreement.

**Trainings were added at the owner's request (#621).** The first version left study sets out. A client can now list them, create one and link it to a portal, under the ordinary agreement to write. It cannot change or delete one: people's answers and review history hang from its items. Each item is checked before anything is written, and the refusal names the faulty one.

**An image is sent apart** (`mcp/images.rs`, #621). A model cannot copy a large file character by character, so `add_image_to_page` answers with a one-time address (15 minutes, kept in memory) that takes the file itself. The address alone allows nothing: when the file arrives, the token, the instance switch, the reach, the agreement and the rights are checked again. Looty never fetches an image from an address the client gives: that would let a trapped page make the server call out. A page with a public link is refused.

**Faulty text is reported, not refused.** KaTeX only runs in the browser, so `ai_pages/math_check.rs` looks for the common mistakes with the list of commands KaTeX accepts (`scripts/katex-commands.mjs`, checked by CI). It can miss some, so it only warns.

**A list of identifiers is a declared reference like a single one** (`need_all`): each is checked against the token, and one out of reach refuses the whole call. An image is checked by its own file as well: a page can show an image that belongs to another workspace or to a personal page, which the person can see but this token cannot.

## Publishing is a separate agreement

An agreement to write never makes content visible outside Looty: once strangers have read something, it cannot be taken back. Publishing needs its own agreement, which shows exactly what will go out and is worth one time only.

The first case is **changing the text of a page that has an active public link** (adding, correcting, rewriting). A title is seen at once by visitors, so renaming such a page is refused. Nothing is written: Looty keeps the proposed text and returns a link. The person sees the page, a warning that it is public and the exact text, then accepts or refuses. **Looty writes the text it showed**, instead of letting the client try again, which could send something else. Accepting takes a revision first and checks the rights again, under the same rule as an agreement to write (the owner, from a browser session). A proposal not answered within 24 hours expires. No agreement to write is needed as well: this one is narrower. Whether the page is public is checked in the transaction that writes, so a link created meanwhile is not missed.

The public mini-site in preparation (portal, [ADR 0028](0028-portals.md)) extends this agreement to its own content: a client may prepare it with an agreement to write, but not put it online. Its agreement shows the ordinary publication preview, and Looty publishes that one.

Changing or moving a task linked to a GitHub issue would rename or close the issue in the person's name (ADR 0026). It is refused in this version, with the reason.

Members and guests who already have access to a page are not "outside": they are part of the workspace's own sharing.

## Teaching the page format

A client cannot guess how to write a formula or a graph in Looty. The guide is the one the assistant already receives (`SYNTAX_GUIDE` in `ai_pages.rs`: Markdown, tables, callouts, LaTeX, Mermaid, `looty-graph`), from a single source so the two never differ. It is offered as a read tool, and the page-writing tools' descriptions carry a short version and point to it, because not every client shows the server's instructions to the model. Blocks the converter does not know (images, embeds, boards) still cannot be written.

## Instance and demo

On by default, with a switch in Administration > Instance. Turning it off blocks every call at once and keeps the tokens, which work again if it is turned back on. In the demo it is refused by the server and shown as unavailable: a visitor's copy expires, and the client's connection would break with it.

## No OAuth for now

A fixed token sent as a header is enough for Claude (claude.ai, Desktop, mobile), Codex CLI, Gemini CLI and VS Code according to their documentation, checked in December 2026. ChatGPT accepts only OAuth or no authentication, so it is not supported. OAuth would make Looty an authorization server; that is a separate piece of work, to open if people ask. On a Claude Team or Enterprise plan the header is shared by the whole organization, so everyone would act as one person: the documentation must warn against it.

## Considered options

- **The token's write access is the agreement**, limited to appending. Simpler, but a trapped page could write at any time for as long as the token lives.
- **A suggestion to accept in Looty for each write.** Safest, but the person must come back for every line.
- **A grant per page, as in ADR 0010.** Too much friction for work across several pages and tasks.
- **A new short-lived token at each request.** Same protection as the agreement, but the person would copy it into the client's settings every time.

## Consequences

- This is a deliberate exception to ADR 0010, which stays unchanged for the assistant. During an agreement, a trapped page can still push the client to copy content it can read into a page others can see, in the agreed workspace, or to spoil pages there. The duration, the chosen workspace, the versions kept, the trash and the absence of publishing limit the damage; they do not remove it.
- Reading is not protected by an agreement: a trapped page can push the client to send what it reads elsewhere with its other tools. Choosing the workspaces is the only guard.
- An agent that runs alone at night cannot write without an agreement less than 24 hours old.
