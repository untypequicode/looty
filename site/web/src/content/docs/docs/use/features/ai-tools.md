---
title: "Connect Claude and other AI tools"
seoTitle: "Connect Claude, VS Code or another MCP client to Looty"
description: "Let Claude, Claude Code, VS Code, Codex or Gemini CLI read the Looty workspaces you choose, and write there only when you agree, for a limited time (MCP server)."
---

An AI tool outside Looty can read your pages, boards, tasks and events, and act there **in your name**: "read Monday's minutes and create the tasks". Each Looty instance has an MCP server for that. MCP is the standard these tools use to talk to other software.

The tool reads **only the workspaces you choose**, and writes **only while you agree to it**.

## Connect a tool

1. In Looty, open **Settings > Connections > Claude and other tools**, then **Connect a tool**.
2. Give it a name (it appears in the history), tick the workspaces it can read, and choose when the connection expires (90 days by default).
3. Copy the address and the key into the tool, as shown below. The key is displayed once.

The address is `https://your-instance/api/mcp`, unless your instance uses a separate domain for other tools: copy the one Looty shows. Create one connection per tool: you can then revoke one without touching the others.

### Claude (claude.ai and the desktop app)

1. Open [claude.ai/customize/connectors](https://claude.ai/customize/connectors), then **Add**, **Add custom connector**.
2. Enter the address and continue.
3. Choose **API key**, then **Authorization: Bearer**, and paste the key alone. If the form shows **Request headers** instead, pick `authorization` and enter `Bearer ` followed by the key.

Claude calls your instance from Anthropic's servers, so the instance must be reachable from the Internet.

:::caution
**On a Claude Team or Enterprise plan, do not connect Looty this way.** The key belongs to the whole organization: everyone would read your workspaces and act in your name. Use Claude Code instead, which keeps the key on your computer.
:::

### Claude Code

```sh
claude mcp add --transport http looty https://looty.example.org/api/mcp --header "Authorization: Bearer YOUR_KEY"
```

### VS Code

Create `.vscode/mcp.json` in your project. VS Code asks for the key the first time, so it is not written in the file.

```json
{
  "inputs": [{ "type": "promptString", "id": "looty-key", "description": "Looty", "password": true }],
  "servers": {
    "looty": {
      "type": "http",
      "url": "https://looty.example.org/api/mcp",
      "headers": { "Authorization": "Bearer ${input:looty-key}" }
    }
  }
}
```

### Codex CLI

In Codex's `config.toml`:

```toml
[mcp_servers.looty]
url = "https://looty.example.org/api/mcp"
http_headers = { "Authorization" = "Bearer YOUR_KEY" }
```

### Gemini CLI

```sh
gemini mcp add --transport http --header "Authorization: Bearer YOUR_KEY" looty https://looty.example.org/api/mcp
```

Any other tool works if it accepts a **Streamable HTTP** address and a fixed header. ChatGPT does not: it requires another kind of connection (OAuth), which Looty does not offer yet.

## Let it write

The first time the tool wants to write, Looty refuses and gives it a link. Open the link, signed in to Looty: you see which tool asks, for which workspace, and choose how long it may write, **from 15 minutes to 24 hours**. Then tell the tool to continue.

The agreement is worth for that tool and that workspace only. When it ends, the tool can still read. You can stop it earlier in **Settings > Connections > Claude and other tools**.

| With your agreement | Never |
| --- | --- |
| Create a training: quiz, questions or flashcards | See or change your answers |
| Create, extend, correct, rewrite or rename a page | Delete for good |
| Move a page to the trash, where you can restore it | Empty the trash |
| Create a notebook, a LaTeX project or a website, write its files, compile a LaTeX project | Publish a website, remove a folder or an uploaded file |
| Create, change and move a task | Share, change permissions, administer |
| Create an event | Mail, Moodle, Drive files, trainings |
| Prepare a [portal](/docs/use/features/portals/): create it, add sections, link pages and trainings, arrange them, take them out, choose its look and home page | Put a portal online, choose who opens it, change its address, withdraw, take offline |

To read, it can list one branch of a large workspace, take up to twenty pages at once, and see the images of a page (4 MB at most each), SVG drawings included. It sees the images of a project too, and the drawings or images your text links to; a large drawing can come as a single image. It reads one branch of a large portal, and reads the text of the PDFs placed in a page (not a scan) and what a drawing says: the texts of its shapes and the arrows between them. It can also get the drawing as an image, handwriting included; the lines are simplified. When an imported page names a file that never reached Looty, it is told so: add the file to the page yourself. It also receives your workspace's LaTeX commands when a page uses them.

In the pages it writes, it can fold a part, such as the answer of an exercise, link to your other pages, and add an image (10 MB at most). It is told when a formula would show as an error, so that it can correct it.

It never goes beyond your own rights: a page you can only read stays read-only for the tool. A task linked to a GitHub issue is refused, because changing it would rename or close the issue in your name.

### Correct without losing anything

A correction replaces one precise passage: the rest of the page does not move. A passage that holds an image, a colour or a comment is refused, because it would be lost. The earlier version is in the page's history.

In a project, the earlier file is kept for 30 days. Find it in the project's menu, **Versions before an AI tool**. The tool writes the cells of a notebook but does not run them: you do.

### Pages and projects visible outside Looty

Even during an agreement, nothing is written directly on a page that has a [public link](/docs/use/features/sharing/). Looty puts the change aside and gives the tool a link: you see the exact text, and the passage it replaces, then accept or refuse. Without an answer, it disappears after 24 hours.

A published website, or the project of a page that has a public link, cannot be changed by a tool: every save would be online at once.

### Portals

The tool prepares the portal, then asks to publish it. You open the link and see the same list as in the portal itself: what changes, what visitors will read, what is left out. Untick what should wait, then publish or refuse. Looty publishes **what this page showed**: if the portal changes in the meantime, nothing goes online and the list is refreshed.

The tool can hide an item, but not take it out of the portal. It cannot add files or trainings either: do that in Looty.

## What it leaves behind

The activity, the task history and the versions of a page show "Ana, via Claude". A version is kept before each change to a page, so you can [restore it](/docs/use/features/documents/).

## Stay safe

- What the tool reads is sent to its provider. Choose the workspaces with that in mind.
- **Personal items** kept in shared workspaces are left out unless you tick the box. Your personal space is a workspace like the others: it is read only if you tick it.
- A page can contain hidden instructions meant to fool an AI. Accept a request to write only if you have just asked for something, and prefer a short duration.
- A key opens only this server, not the [API](/docs/use/features/api-webhooks/). Revoke it as soon as you doubt it: the tool loses access at once.

## For administrators

The server is on by default. **Administration > Instance > Claude and other tools** blocks every call at once; people's connections are kept and work again if you turn it back on. It is not available in the demo.
