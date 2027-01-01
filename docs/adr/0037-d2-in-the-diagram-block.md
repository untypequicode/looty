# 0037 - D2 is a second language of the diagram block, not a new block

Status: accepted

Context: architecture diagrams (nested containers, services, databases) are laborious in Mermaid. D2 and PlantUML were considered (#666). PlantUML needs a Java server, or sends the text of the diagram to a public one.

Decision: **the diagram block gets an `engine` attribute** (`d2`; absent means Mermaid). The node keeps its name `mermaid`: an older app still connected to a shared document would delete a node type it does not know, while it ignores an attribute. In HTML it is `data-engine="d2"`, in Markdown (export, import, AI tools, study items) a ```` ```d2 ```` fence.

**Drawn in the browser, offline.** The engine (`@d2lang/d2`, MPL-2.0, WebAssembly) and its fonts are part of the app, loaded only when a D2 diagram is shown, and run in a worker stopped after 15 seconds.

**The diagram styles apply.** The palette of the style replaces the colours of the D2 theme, in light and dark; "sketch" and the ELK or dagre layout follow the style too. The font does not: D2 measures text with its own fonts and only accepts others as TTF files. Colours written in the diagram keep priority, as with Mermaid.

**No request to another site.** The SVG is sanitised like Mermaid's. D2 icons are usually `https://` addresses, which would tell another site who reads the page: they are removed, and the author sees a note. Images uploaded to Looty (`/uploads/…`) are shown. Links written in a diagram are not clickable.

Consequences: about 6.5 MB more to download the first time someone opens a D2 diagram. Only the first board of a multi-board D2 file is drawn. An older app shows a D2 block as an invalid Mermaid diagram until it is updated.
