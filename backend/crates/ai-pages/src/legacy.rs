//! Lecture d'un ancien HTML de page que l'éditeur n'a jamais converti et qui porte plus que du texte (tableau, image,
//! couleur…). Rien n'en est réécrit : le Markdown rendu sert à lire, donc tout est gardé, et ce qui n'a pas de forme
//! écrite est nommé à sa place plutôt que de disparaître.

use super::html::{attr, tokenize, Tok};
use super::indent;

enum Node {
    Text(String),
    El(String, Vec<(String, String)>, Vec<Node>),
}

/// Arbre tolérant : une fermeture sans ouverture est ignorée, une balise jamais fermée l'est à la fin de son parent.
fn tree(html: &str) -> Vec<Node> {
    let mut stack: Vec<(String, Vec<(String, String)>, Vec<Node>)> = vec![(String::new(), vec![], vec![])];
    for t in tokenize(html) {
        match t {
            Tok::Text(s) => stack.last_mut().expect("root").2.push(Node::Text(s)),
            Tok::Open(n, a) => stack.push((n, a, vec![])),
            Tok::Close(n) => {
                let Some(at) = stack.iter().rposition(|(x, _, _)| *x == n).filter(|i| *i > 0) else { continue };
                while stack.len() > at {
                    let (n, a, c) = stack.pop().expect("above the root");
                    stack.last_mut().expect("root").2.push(Node::El(n, a, c));
                }
            }
        }
    }
    while stack.len() > 1 {
        let (n, a, c) = stack.pop().expect("above the root");
        stack.last_mut().expect("root").2.push(Node::El(n, a, c));
    }
    stack.pop().map(|r| r.2).unwrap_or_default()
}

const BLOCKS: &[&str] = &["p", "div", "h1", "h2", "h3", "h4", "h5", "h6", "ul", "ol", "li", "blockquote", "pre", "hr", "table", "thead", "tbody", "tr", "td", "th", "details", "summary", "img", "iframe", "video", "audio", "figure", "section", "article"];
const MAX_DEPTH: usize = 60;

struct Reader {
    /// Ce qui n'a pas pu être rendu.
    lost: Vec<String>,
}

fn raw(nodes: &[Node]) -> String {
    nodes.iter().map(|n| match n { Node::Text(t) => t.clone(), Node::El(_, _, c) => raw(c) }).collect()
}

impl Reader {
    fn unreadable(&mut self, what: &str) -> String {
        if !self.lost.iter().any(|l| l == what) {
            self.lost.push(what.to_string());
        }
        format!("[bloc non textuel : {what}]")
    }

    fn inline(&mut self, nodes: &[Node], depth: usize) -> String {
        if depth > MAX_DEPTH {
            return raw(nodes);
        }
        let mut out = String::new();
        for n in nodes {
            let (name, attrs, children) = match n {
                Node::Text(t) => {
                    out.push_str(&t.replace(['\n', '\r'], " "));
                    continue;
                }
                Node::El(n, a, c) => (n.as_str(), a, c),
            };
            let kind = attr(attrs, "data-type").unwrap_or("");
            // La source d'une formule est dans l'attribut : c'est lui que la page affiche.
            if let (true, Some(l)) = (kind.starts_with("math"), attr(attrs, "latex")) {
                out.push_str(&if kind == "math-block" { format!("$$\n{l}\n$$") } else { format!("${l}$") });
                continue;
            }
            let inner = self.inline(children, depth + 1);
            let mark = |m: &str| if inner.trim().is_empty() { inner.clone() } else { format!("{m}{}{m}", inner.trim()) };
            out.push_str(&match name {
                "strong" | "b" => mark("**"),
                "em" | "i" => mark("*"),
                "s" | "del" | "strike" => mark("~~"),
                "code" => mark("`"),
                "a" => match attr(attrs, "href") {
                    Some(h) if !inner.trim().is_empty() => format!("[{}]({h})", inner.trim()),
                    _ => inner,
                },
                "br" => "  \n".into(),
                "img" => self.unreadable("image"),
                "input" => String::new(),
                _ => inner,
            });
        }
        out
    }

    fn blocks(&mut self, nodes: &[Node], depth: usize) -> Vec<String> {
        if depth > MAX_DEPTH {
            return vec![raw(nodes)];
        }
        let mut out: Vec<String> = Vec::new();
        let mut run: Vec<&Node> = Vec::new();
        for n in nodes {
            let block = matches!(n, Node::El(n, a, _) if BLOCKS.contains(&n.as_str()) || attr(a, "data-type") == Some("math-block"));
            if !block {
                run.push(n);
                continue;
            }
            self.flush(&mut run, &mut out, depth);
            if let Node::El(name, attrs, children) = n {
                let text = self.block(name, attrs, children, depth + 1);
                if !text.trim().is_empty() {
                    out.push(text);
                }
            }
        }
        self.flush(&mut run, &mut out, depth);
        out
    }

    fn flush(&mut self, run: &mut Vec<&Node>, out: &mut Vec<String>, depth: usize) {
        let text: String = run.drain(..).map(|n| self.inline(std::slice::from_ref(n), depth)).collect();
        if !text.trim().is_empty() {
            out.push(text.trim().to_string());
        }
    }

    fn block(&mut self, name: &str, attrs: &[(String, String)], children: &[Node], depth: usize) -> String {
        let kind = attr(attrs, "data-type").unwrap_or("");
        match (name, kind) {
            (_, "math-block") => format!("$$\n{}\n$$", attr(attrs, "latex").map(str::to_string).unwrap_or_else(|| raw(children))),
            (_, "mermaid") => format!("```{}\n{}\n```", if attr(attrs, "data-engine") == Some("d2") { "d2" } else { "mermaid" }, raw(children)),
            (_, "graph") => format!("```looty-graph\n{}\n```", raw(children)),
            (_, "pdf") => self.unreadable(&format!("pdf {}", attr(attrs, "data-name").unwrap_or("")).trim().to_string()),
            (_, "excalidraw" | "board-block" | "agenda-block") => self.unreadable(kind),
            (_, "embed") => format!("{} {}", self.unreadable("embed"), attr(attrs, "data-src").unwrap_or("")).trim().to_string(),
            ("h1" | "h2" | "h3" | "h4" | "h5" | "h6", _) => format!("{} {}", "#".repeat(name[1..].parse().unwrap_or(1)), self.inline(children, depth).trim()),
            ("hr", _) => "---".into(),
            ("img", _) => match attr(attrs, "alt").filter(|a| !a.trim().is_empty()) {
                Some(alt) => format!("{} {}", self.unreadable("image"), alt.trim()),
                None => self.unreadable("image"),
            },
            ("iframe" | "video" | "audio", _) => self.unreadable(name),
            ("pre", _) => {
                let lang = children.iter().find_map(|c| if let Node::El(n, a, _) = c { (n == "code").then(|| attr(a, "class").and_then(|c| c.strip_prefix("language-")))? } else { None }).unwrap_or("");
                format!("```{lang}\n{}\n```", raw(children).trim_end_matches('\n'))
            }
            ("blockquote", "notice") => format!(":::{}\n{}\n:::", attr(attrs, "data-notice-type").unwrap_or("info"), self.blocks(children, depth).join("\n\n")),
            ("blockquote", _) => indent(&self.blocks(children, depth).join("\n\n"), "> "),
            ("ul" | "ol", _) => self.list(name, children, depth),
            ("table", _) => self.table(children, depth),
            ("details", _) => {
                let (head, rest): (Vec<&Node>, Vec<&Node>) = children.iter().partition(|c| matches!(c, Node::El(n, _, _) if n == "summary"));
                let title = head.iter().map(|n| if let Node::El(_, _, c) = n { self.inline(c, depth) } else { String::new() }).collect::<String>();
                let inner: Vec<String> = rest.into_iter().flat_map(|n| self.blocks(std::slice::from_ref(n), depth)).collect();
                format!("{}\n{}\n:::", format!(":::details {}", title.trim()).trim_end(), inner.join("\n\n"))
            }
            ("summary", _) => format!("**{}**", self.inline(children, depth).trim()),
            _ => self.blocks(children, depth).join("\n\n"),
        }
    }

    fn list(&mut self, name: &str, children: &[Node], depth: usize) -> String {
        let mut out = Vec::new();
        for c in children {
            let Node::El(tag, attrs, inner) = c else { continue };
            // Liste posée directement dans une liste : HTML mal formé, mais courant.
            let body = if tag == "li" { self.blocks(inner, depth).join("\n") } else { self.block(tag, attrs, inner, depth + 1) };
            let marker = match attr(attrs, "data-checked") {
                Some(v) => format!("- [{}] ", if v == "true" { "x" } else { " " }),
                None if name == "ol" => format!("{}. ", out.len() + 1),
                None => "- ".into(),
            };
            let pad = " ".repeat(marker.len());
            out.push(format!("{marker}{}", indent(&body, &pad).trim_start()));
        }
        out.join("\n")
    }

    fn table(&mut self, children: &[Node], depth: usize) -> String {
        fn rows<'a>(nodes: &'a [Node], out: &mut Vec<&'a [Node]>) {
            for n in nodes {
                match n {
                    Node::El(t, _, c) if t == "tr" => out.push(c),
                    Node::El(_, _, c) => rows(c, out),
                    Node::Text(_) => {}
                }
            }
        }
        let mut found = Vec::new();
        rows(children, &mut found);
        let mut lines = Vec::new();
        for r in found {
            let cells: Vec<String> = r
                .iter()
                .filter_map(|c| match c {
                    Node::El(t, _, inner) if t == "td" || t == "th" => Some(self.blocks(inner, depth + 1).join(" ").replace('\n', " ").replace('|', "\\|")),
                    _ => None,
                })
                .collect();
            if cells.is_empty() {
                continue;
            }
            let n = cells.len();
            lines.push(format!("| {} |", cells.join(" | ")));
            if lines.len() == 1 {
                lines.push(format!("|{}", " --- |".repeat(n)));
            }
        }
        lines.join("\n")
    }
}

/// Markdown à lire d'un ancien HTML, et ce qui n'a pas pu être rendu.
pub fn readable(html: &str) -> (String, Vec<String>) {
    let mut r = Reader { lost: vec![] };
    let text = r.blocks(&tree(html), 0).join("\n\n");
    (text, r.lost)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_page_with_a_table_keeps_its_formulas_and_its_structure() {
        let html = r#"<h2>Morphismes</h2><p>Soit <span data-type="math-inline" latex="\varphi : G \to H"></span> un <strong>morphisme</strong> &amp; son noyau.</p>
            <div data-type="math-block" latex="\ker \varphi = \{x\}"></div>
            <table><tbody><tr><th><p>Groupe</p></th><th>Ordre</th></tr><tr><td><span data-type="math-inline" latex="S_3"></span></td><td><p>6</p></td></tr></tbody></table>
            <ul><li><p>un</p><ul><li>deux</li></ul></li></ul><ul data-type="taskList"><li data-checked="true"><label><input type="checkbox"></label><div><p>fait</p></div></li></ul>
            <pre><code class="language-python">a = 1
b = 2</code></pre><img src="/uploads/a.png" alt="Schéma"><details><summary>Correction</summary><div data-type="toggle-content"><p>Oui</p></div></details>"#;
        let (md, lost) = readable(html);
        assert_eq!(
            md,
            "## Morphismes\n\nSoit $\\varphi : G \\to H$ un **morphisme** & son noyau.\n\n$$\n\\ker \\varphi = \\{x\\}\n$$\n\n| Groupe | Ordre |\n| --- | --- |\n| $S_3$ | 6 |\n\n- un\n  - deux\n\n- [x] fait\n\n```python\na = 1\nb = 2\n```\n\n[bloc non textuel : image] Schéma\n\n:::details Correction\nOui\n:::"
        );
        assert_eq!(lost, ["image"]);
    }

    #[test]
    fn malformed_html_never_loses_text() {
        let (md, lost) = readable("<p>un <b>deux</p></i><ul>x<li>trois</ul>quatre <img src=x> cinq");
        for word in ["un", "deux", "trois", "quatre", "cinq", "[bloc non textuel : image]"] {
            assert!(md.contains(word), "{word}: {md}");
        }
        assert_eq!(lost, ["image"]);
        assert_eq!(readable("  "), (String::new(), vec![]));
        assert!(readable(&"<div>".repeat(5000)).0.is_empty());
    }
}
