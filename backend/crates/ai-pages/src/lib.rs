//! Pages <-> Markdown pour les agents IA.
//!
//! Le texte d'une page vit dans son état Yjs (`pages.yjs_state`, fragment « default » au
//! format de ProseMirror/Tiptap) ; `pages.content` n'est que l'ancien HTML, relu seulement
//! quand la page n'a jamais été ouverte dans l'éditeur. Les agents lisent et écrivent du
//! Markdown : ce module le convertit depuis et vers cet état Yjs, avec les mêmes nœuds que
//! l'éditeur (formules `mathBlock`/`mathInline`, `mermaid`, `graph`, encadrés `notice`…).
//! Écrire de l'Yjs (plutôt que remplacer le HTML) garde l'historique et l'édition
//! collaborative cohérents ; voir docs/adr/0010.

use std::collections::HashMap;
use std::sync::Arc;

use yrs::types::text::Diff;
use yrs::types::xml::{XmlElementPrelim, XmlFragment, XmlOut, XmlTextPrelim};
use yrs::updates::decoder::Decode;
use yrs::{Any, Doc, Options, OffsetKind, ReadTxn, StateVector, Text, Transact, Update, Xml};

mod html;
mod legacy;
mod math_check;
mod rich_md;
pub use legacy::readable;
pub use math_check::problems;
pub use html::{blocks_to_state, html_to_blocks, state_to_html};
pub use rich_md::{html_to_markdown, markdown_for_github, mentioned_logins};

const FRAGMENT: &str = "default";

/// Texte maximal renvoyé à un modèle pour une page (le reste est signalé comme coupé).
pub const MAX_READ_CHARS: usize = 60_000;

// ---------------------------------------------------------------------------
// Markdown -> blocs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub name: &'static str,
    pub href: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Inline {
    Text(String, Vec<Mark>),
    Math(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading(u8, Vec<Inline>),
    Para(Vec<Inline>),
    Bullet(Vec<Vec<Block>>),
    Ordered(Vec<Vec<Block>>),
    Tasks(Vec<(bool, Vec<Block>)>),
    Code(Option<String>, String),
    Quote(Vec<Block>),
    Notice(String, Vec<Block>),
    /// Bloc repliable : ouvert d'emblée ou non, titre, contenu.
    Toggle(bool, Vec<Inline>, Vec<Block>),
    Rule,
    Math(String),
    Mermaid(String),
    /// Nœud `mermaid` dont l'attribut `engine` vaut `d2` (ADR 0037).
    D2(String),
    Graph(String),
    /// Première ligne = en-tête.
    Table(Vec<Vec<Vec<Inline>>>),
}

fn is_fence(l: &str) -> Option<(char, usize, &str)> {
    let t = l.trim_start();
    let c = t.chars().next()?;
    if c != '`' && c != '~' {
        return None;
    }
    let n = t.chars().take_while(|x| *x == c).count();
    if n < 3 {
        return None;
    }
    Some((c, n, t[n..].trim()))
}

fn heading_of(l: &str) -> Option<(u8, &str)> {
    let n = l.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&n) && l[n..].starts_with(' ') {
        Some((n as u8, l[n..].trim().trim_end_matches('#').trim_end()))
    } else {
        None
    }
}

fn is_rule(l: &str) -> bool {
    let t = l.trim();
    t.len() >= 3 && ["-", "*", "_"].iter().any(|c| t.chars().all(|x| x.to_string() == *c || x == ' ') && t.matches(c).count() >= 3)
}

/// (indentation, ordonnée, reste après le marqueur)
fn list_marker(l: &str) -> Option<(usize, bool, &str)> {
    let indent = l.len() - l.trim_start().len();
    let t = l.trim_start();
    for m in ["- ", "* ", "+ "] {
        if let Some(r) = t.strip_prefix(m) {
            return Some((indent, false, r));
        }
    }
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if (1..=9).contains(&digits) && (t[digits..].starts_with(". ") || t[digits..].starts_with(") ")) {
        return Some((indent, true, &t[digits + 2..]));
    }
    None
}

fn is_table_sep(l: &str) -> bool {
    let t = l.trim();
    t.contains('-') && t.contains('|') && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

fn split_row(l: &str) -> Vec<String> {
    let t = l.trim().trim_start_matches('|').trim_end_matches('|');
    let mut cells = vec![];
    let mut cur = String::new();
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&'|') {
            cur.push('|');
            chars.next();
        } else if c == '|' {
            cells.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    cells.push(cur.trim().to_string());
    cells
}

fn starts_block(l: &str) -> bool {
    is_fence(l).is_some()
        || heading_of(l).is_some()
        || l.trim_start().starts_with('>')
        || list_marker(l).is_some()
        || l.trim_start().starts_with("$$")
        || l.trim_start().starts_with(":::")
        || is_rule(l)
}

/// Contenu d'un bloc `:::` ouvert juste avant `from`, et le rang après sa fermeture. Les blocs `:::` qu'il contient
/// ont la leur, et un bloc de code peut en montrer sans rien fermer.
fn until_close<'a, 'b>(lines: &'b [&'a str], from: usize) -> (&'b [&'a str], usize) {
    let (mut depth, mut fence): (usize, Option<(char, usize)>) = (1, None);
    for (i, l) in lines.iter().enumerate().skip(from) {
        let t = l.trim();
        match (fence, is_fence(l)) {
            (Some((c, n)), _) => {
                if t.len() >= n && t.chars().all(|x| x == c) {
                    fence = None;
                }
                continue;
            }
            (None, Some((c, n, _))) => {
                fence = Some((c, n));
                continue;
            }
            _ => {}
        }
        if t == ":::" {
            depth -= 1;
            if depth == 0 {
                return (&lines[from..i], i + 1);
            }
        } else if t.starts_with(":::") {
            depth += 1;
        }
    }
    (&lines[from.min(lines.len())..], lines.len())
}

/// Niveaux de listes, citations et encadrés imbriqués ; au-delà, le texte reste tel quel.
const MAX_NESTING: usize = 20;

pub fn parse_markdown(md: &str) -> Vec<Block> {
    let lines: Vec<&str> = md.lines().collect();
    parse_blocks(&lines, 0)
}

fn parse_blocks(lines: &[&str], depth: usize) -> Vec<Block> {
    // Imbrication sans limite (« - - - - … ») : la récursion épuiserait la pile et arrêterait le serveur.
    if depth > MAX_NESTING {
        return vec![Block::Para(vec![Inline::Text(lines.join(" ").trim().to_string(), vec![])])];
    }
    let mut out = vec![];
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        if l.trim().is_empty() {
            i += 1;
            continue;
        }
        if let Some((c, n, info)) = is_fence(l) {
            let mut body = vec![];
            i += 1;
            while i < lines.len() {
                let t = lines[i].trim();
                if t.chars().all(|x| x == c) && t.len() >= n {
                    break;
                }
                body.push(lines[i]);
                i += 1;
            }
            i += 1;
            let text = body.join("\n");
            let lang = info.split_whitespace().next().unwrap_or("").to_lowercase();
            out.push(match lang.as_str() {
                "mermaid" => Block::Mermaid(text),
                "d2" => Block::D2(text),
                "looty-graph" | "graph" => Block::Graph(text),
                "math" => Block::Math(text),
                "" => Block::Code(None, text),
                _ => Block::Code(Some(lang), text),
            });
            continue;
        }
        let t = l.trim();
        if let Some(rest) = t.strip_prefix("$$") {
            if let Some(one) = rest.strip_suffix("$$").filter(|_| !rest.is_empty()) {
                out.push(Block::Math(one.trim().to_string()));
                i += 1;
                continue;
            }
            let mut body = vec![];
            if !rest.trim().is_empty() {
                body.push(rest.trim());
            }
            i += 1;
            while i < lines.len() && !lines[i].trim().ends_with("$$") {
                body.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                let last = lines[i].trim().trim_end_matches("$$").trim();
                if !last.is_empty() {
                    body.push(last);
                }
            }
            i += 1;
            out.push(Block::Math(body.join("\n")));
            continue;
        }
        if let Some(kind) = t.strip_prefix(":::") {
            let kind = kind.trim();
            if !kind.is_empty() {
                i += 1;
                let (body, next) = until_close(lines, i);
                i = next;
                let (word, title) = kind.split_once(char::is_whitespace).unwrap_or((kind, ""));
                if matches!(word, "details" | "details-open") {
                    out.push(Block::Toggle(word == "details-open", parse_inline(title.trim()), parse_blocks(body, depth + 1)));
                    continue;
                }
                // L'éditeur n'a pas de titre d'encadré : il devient sa première ligne, en gras. Un type inconnu est
                // un encadré d'information, et son nom en est le titre (`structure` le signale).
                let known = ["info", "success", "warning", "tip"].contains(&word);
                let title = if known { title.trim() } else { kind };
                let mut inner = parse_blocks(body, depth + 1);
                if !title.is_empty() {
                    let bold = parse_inline(title).into_iter().map(|i| match i {
                        Inline::Text(t, mut m) => {
                            if !m.iter().any(|x| x.name == "bold") {
                                m.push(Mark { name: "bold", href: None });
                            }
                            Inline::Text(t, m)
                        }
                        math => math,
                    });
                    inner.insert(0, Block::Para(bold.collect()));
                }
                out.push(Block::Notice(if known { word } else { "info" }.to_string(), inner));
                continue;
            }
        }
        if let Some((level, text)) = heading_of(l) {
            out.push(Block::Heading(level, parse_inline(text)));
            i += 1;
            continue;
        }
        if is_rule(l) && list_marker(l).is_none_or(|(_, _, r)| r.trim().chars().all(|c| matches!(c, '-' | '*' | '_' | ' '))) {
            out.push(Block::Rule);
            i += 1;
            continue;
        }
        if t.starts_with('>') {
            let mut body = vec![];
            while i < lines.len() && lines[i].trim_start().starts_with('>') {
                let s = lines[i].trim_start().trim_start_matches('>');
                body.push(s.strip_prefix(' ').unwrap_or(s));
                i += 1;
            }
            out.push(Block::Quote(parse_blocks(&body, depth + 1)));
            continue;
        }
        if l.contains('|') && i + 1 < lines.len() && is_table_sep(lines[i + 1]) {
            let mut rows = vec![split_row(l)];
            i += 2;
            while i < lines.len() && lines[i].contains('|') && !lines[i].trim().is_empty() {
                rows.push(split_row(lines[i]));
                i += 1;
            }
            let width = rows[0].len();
            out.push(Block::Table(
                rows.into_iter()
                    .map(|mut r| {
                        r.resize(width, String::new());
                        r.iter().map(|c| parse_inline(c)).collect()
                    })
                    .collect(),
            ));
            continue;
        }
        if let Some((base, ordered, _)) = list_marker(l) {
            let mut items: Vec<Vec<String>> = vec![];
            while i < lines.len() {
                let cur = lines[i];
                if cur.trim().is_empty() {
                    // Ligne vide : la liste continue seulement si la suite est un item ou indentée.
                    let next = lines.get(i + 1).copied().unwrap_or("");
                    let more = list_marker(next).is_some_and(|(ind, o, _)| ind >= base && (ind > base || o == ordered))
                        || (!next.trim().is_empty() && next.len() - next.trim_start().len() > base);
                    if !more {
                        break;
                    }
                    if let Some(item) = items.last_mut() {
                        item.push(String::new());
                    }
                    i += 1;
                    continue;
                }
                match list_marker(cur) {
                    Some((ind, o, rest)) if ind == base && o == ordered => items.push(vec![rest.to_string()]),
                    Some((ind, _, _)) if ind <= base => break,
                    _ => {
                        let ind = cur.len() - cur.trim_start().len();
                        if ind <= base && !items.is_empty() && starts_block(cur) {
                            break;
                        }
                        if ind <= base && items.is_empty() {
                            break;
                        }
                        // Une espace insécable occupe plusieurs octets.
                        let mut strip = ind.min(base + 2);
                        while !cur.is_char_boundary(strip) {
                            strip -= 1;
                        }
                        if let Some(item) = items.last_mut() {
                            item.push(cur[strip..].to_string());
                        }
                    }
                }
                i += 1;
            }
            let parsed: Vec<Vec<String>> = items;
            let task_of = |first: &str| -> Option<(bool, String)> {
                let f = first.trim_start();
                if let Some(r) = f.strip_prefix("[ ] ") {
                    Some((false, r.to_string()))
                } else if let Some(r) = f.strip_prefix("[x] ").or_else(|| f.strip_prefix("[X] ")) {
                    Some((true, r.to_string()))
                } else {
                    None
                }
            };
            let is_tasks = !ordered && parsed.first().and_then(|it| it.first()).is_some_and(|f| task_of(f).is_some());
            if is_tasks {
                out.push(Block::Tasks(
                    parsed
                        .into_iter()
                        .map(|mut it| {
                            let (done, first) = task_of(&it[0]).unwrap_or((false, it[0].clone()));
                            it[0] = first;
                            let refs: Vec<&str> = it.iter().map(String::as_str).collect();
                            (done, parse_blocks(&refs, depth + 1))
                        })
                        .collect(),
                ));
            } else {
                let blocks: Vec<Vec<Block>> = parsed
                    .into_iter()
                    .map(|it| {
                        let refs: Vec<&str> = it.iter().map(String::as_str).collect();
                        parse_blocks(&refs, depth + 1)
                    })
                    .collect();
                out.push(if ordered { Block::Ordered(blocks) } else { Block::Bullet(blocks) });
            }
            continue;
        }
        // Paragraphe : lignes jusqu'à la prochaine ligne vide ou le prochain bloc.
        let mut para = vec![t.to_string()];
        i += 1;
        while i < lines.len() && !lines[i].trim().is_empty() && !starts_block(lines[i]) && !(lines[i].contains('|') && i + 1 < lines.len() && is_table_sep(lines[i + 1])) {
            para.push(lines[i].trim().to_string());
            i += 1;
        }
        out.push(Block::Para(parse_inline(&para.join(" "))));
    }
    out
}

// ---------------------------------------------------------------------------
// Markdown en ligne
// ---------------------------------------------------------------------------

pub fn parse_inline(s: &str) -> Vec<Inline> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = vec![];
    inline(&chars, &mut vec![], &mut out);
    out
}

fn find(chars: &[char], from: usize, pat: &str) -> Option<usize> {
    let p: Vec<char> = pat.chars().collect();
    (from..chars.len().saturating_sub(p.len() - 1)).find(|&i| chars[i..i + p.len()] == p[..])
}

fn push_text(out: &mut Vec<Inline>, text: &str, marks: &[Mark]) {
    if text.is_empty() {
        return;
    }
    if let Some(Inline::Text(prev, pm)) = out.last_mut() {
        if pm == marks {
            prev.push_str(text);
            return;
        }
    }
    out.push(Inline::Text(text.to_string(), marks.to_vec()));
}

fn inline(chars: &[char], marks: &mut Vec<Mark>, out: &mut Vec<Inline>) {
    let mut buf = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let prev_alnum = i > 0 && chars[i - 1].is_alphanumeric();
        if c == '\\' && i + 1 < chars.len() && chars[i + 1].is_ascii_punctuation() {
            buf.push(chars[i + 1]);
            i += 2;
            continue;
        }
        if c == '`' {
            if let Some(end) = find(chars, i + 1, "`") {
                if end > i + 1 {
                    push_text(out, &buf, marks);
                    buf.clear();
                    let mut m = marks.clone();
                    m.push(Mark { name: "code", href: None });
                    push_text(out, &chars[i + 1..end].iter().collect::<String>(), &m);
                    i = end + 1;
                    continue;
                }
            }
        }
        if c == '$' && i + 1 < chars.len() && !chars[i + 1].is_whitespace() && chars[i + 1] != '$' {
            // Formule en ligne : fermeture sans espace avant, non suivie d'un chiffre (« 5 $ et 6 $ »).
            let mut j = i + 1;
            let mut found = None;
            while j < chars.len() {
                if chars[j] == '$' && !chars[j - 1].is_whitespace() && chars[j - 1] != '\\' && !chars.get(j + 1).is_some_and(|x| x.is_ascii_digit()) {
                    found = Some(j);
                    break;
                }
                j += 1;
            }
            if let Some(end) = found {
                push_text(out, &buf, marks);
                buf.clear();
                out.push(Inline::Math(chars[i + 1..end].iter().collect()));
                i = end + 1;
                continue;
            }
        }
        if c == '[' {
            if let Some(close) = find(chars, i + 1, "](") {
                if let Some(end) = find(chars, close + 2, ")") {
                    push_text(out, &buf, marks);
                    buf.clear();
                    let href: String = chars[close + 2..end].iter().collect();
                    marks.push(Mark { name: "link", href: Some(href.trim().to_string()) });
                    inline(&chars[i + 1..close], marks, out);
                    marks.pop();
                    i = end + 1;
                    continue;
                }
            }
        }
        let mut consumed = false;
        for (pat, name) in [("**", "bold"), ("__", "bold"), ("~~", "strike"), ("*", "italic"), ("_", "italic")] {
            let p: Vec<char> = pat.chars().collect();
            if !chars[i..].starts_with(&p) || (pat == "_" && prev_alnum) || (p.len() == 1 && chars.get(i + 1) == Some(&c)) {
                continue;
            }
            if chars.get(i + p.len()).is_none_or(|a| a.is_whitespace()) {
                continue;
            }
            if let Some(end) = find(chars, i + p.len(), pat) {
                if end > i + p.len() && !chars[end - 1].is_whitespace() {
                    push_text(out, &buf, marks);
                    buf.clear();
                    marks.push(Mark { name, href: None });
                    inline(&chars[i + p.len()..end], marks, out);
                    marks.pop();
                    i = end + p.len();
                    consumed = true;
                    break;
                }
            }
        }
        if consumed {
            continue;
        }
        buf.push(c);
        i += 1;
    }
    push_text(out, &buf, marks);
}

// ---------------------------------------------------------------------------
// Blocs -> Yjs
// ---------------------------------------------------------------------------

type Attrs = HashMap<Arc<str>, Any>;

fn mark_attrs(marks: &[Mark]) -> Attrs {
    marks
        .iter()
        .map(|m| {
            let mut v: HashMap<String, Any> = HashMap::new();
            if let Some(h) = &m.href {
                v.insert("href".into(), Any::from(h.as_str()));
            }
            (Arc::from(m.name), Any::Map(Arc::new(v)))
        })
        .collect()
}

fn write_inlines<P: XmlFragment>(txn: &mut yrs::TransactionMut, parent: &P, inlines: &[Inline]) {
    let mut cur: Option<yrs::XmlTextRef> = None;
    let mut active: Vec<&'static str> = vec![];
    for inl in inlines {
        match inl {
            Inline::Text(t, marks) => {
                let text = match &cur {
                    Some(x) => x.clone(),
                    None => {
                        let x = parent.push_back(txn, XmlTextPrelim::new(""));
                        cur = Some(x.clone());
                        x
                    }
                };
                let at = text.len(txn);
                let mut attrs = mark_attrs(marks);
                // Le texte inséré hérite de la mise en forme de ce qui précède : on retire explicitement le reste.
                for name in active.iter() {
                    attrs.entry(Arc::from(*name)).or_insert(Any::Null);
                }
                active = marks.iter().map(|m| m.name).collect();
                if attrs.is_empty() {
                    text.insert(txn, at, t);
                } else {
                    text.insert_with_attributes(txn, at, t, attrs);
                }
            }
            Inline::Math(src) => {
                cur = None;
                active.clear();
                let el = parent.push_back(txn, XmlElementPrelim::empty("mathInline"));
                el.push_back(txn, XmlTextPrelim::new(src.as_str()));
            }
        }
    }
}

fn source_node<P: XmlFragment>(txn: &mut yrs::TransactionMut, parent: &P, at: u32, tag: &str, src: &str) -> yrs::XmlElementRef {
    let el = parent.insert(txn, at, XmlElementPrelim::empty(tag));
    if !src.is_empty() {
        el.push_back(txn, XmlTextPrelim::new(src));
    }
    el
}

fn write_blocks<P: XmlFragment>(txn: &mut yrs::TransactionMut, parent: &P, blocks: &[Block]) {
    let end = parent.len(txn);
    write_blocks_at(txn, parent, end, blocks);
}

/// Écrit des blocs à partir du rang `at` ; chaque bloc donne exactement un nœud.
fn write_blocks_at<P: XmlFragment>(txn: &mut yrs::TransactionMut, parent: &P, at: u32, blocks: &[Block]) {
    for (at, b) in (at..).zip(blocks) {
        match b {
            Block::Heading(level, inl) => {
                let el = parent.insert(txn, at, XmlElementPrelim::empty("heading"));
                el.insert_attribute(txn, "level", Any::from(*level as f64));
                write_inlines(txn, &el, inl);
            }
            Block::Para(inl) => {
                let el = parent.insert(txn, at, XmlElementPrelim::empty("paragraph"));
                write_inlines(txn, &el, inl);
            }
            Block::Bullet(items) | Block::Ordered(items) => {
                let tag = if matches!(b, Block::Bullet(_)) { "bulletList" } else { "orderedList" };
                let list = parent.insert(txn, at, XmlElementPrelim::empty(tag));
                for it in items {
                    let li = list.push_back(txn, XmlElementPrelim::empty("listItem"));
                    write_item(txn, &li, it);
                }
            }
            Block::Tasks(items) => {
                let list = parent.insert(txn, at, XmlElementPrelim::empty("taskList"));
                for (done, it) in items {
                    let li = list.push_back(txn, XmlElementPrelim::empty("taskItem"));
                    li.insert_attribute(txn, "checked", Any::Bool(*done));
                    write_item(txn, &li, it);
                }
            }
            Block::Code(lang, text) => {
                let el = parent.insert(txn, at, XmlElementPrelim::empty("codeBlock"));
                if let Some(l) = lang {
                    el.insert_attribute(txn, "language", l.as_str());
                }
                if !text.is_empty() {
                    el.push_back(txn, XmlTextPrelim::new(text.as_str()));
                }
            }
            Block::Quote(inner) => {
                let el = parent.insert(txn, at, XmlElementPrelim::empty("blockquote"));
                write_blocks(txn, &el, inner);
                ensure_content(txn, &el);
            }
            Block::Notice(kind, inner) => {
                let el = parent.insert(txn, at, XmlElementPrelim::empty("notice"));
                el.insert_attribute(txn, "type", kind.as_str());
                write_blocks(txn, &el, inner);
                ensure_content(txn, &el);
            }
            Block::Toggle(open, title, inner) => {
                let el = parent.insert(txn, at, XmlElementPrelim::empty("toggle"));
                el.insert_attribute(txn, "open", Any::Bool(*open));
                let summary = el.push_back(txn, XmlElementPrelim::empty("toggleSummary"));
                write_inlines(txn, &summary, title);
                let content = el.push_back(txn, XmlElementPrelim::empty("toggleContent"));
                write_item(txn, &content, inner);
            }
            Block::Rule => {
                parent.insert(txn, at, XmlElementPrelim::empty("horizontalRule"));
            }
            Block::Math(s) => {
                source_node(txn, parent, at, "mathBlock", s);
            }
            Block::Mermaid(s) => {
                source_node(txn, parent, at, "mermaid", s);
            }
            Block::D2(s) => {
                source_node(txn, parent, at, "mermaid", s).insert_attribute(txn, "engine", "d2");
            }
            Block::Graph(s) => {
                source_node(txn, parent, at, "graph", s);
            }
            Block::Table(rows) => {
                let table = parent.insert(txn, at, XmlElementPrelim::empty("table"));
                for (r, row) in rows.iter().enumerate() {
                    let tr = table.push_back(txn, XmlElementPrelim::empty("tableRow"));
                    for cell in row {
                        let td = tr.push_back(txn, XmlElementPrelim::empty(if r == 0 { "tableHeader" } else { "tableCell" }));
                        let p = td.push_back(txn, XmlElementPrelim::empty("paragraph"));
                        write_inlines(txn, &p, cell);
                    }
                }
            }
        }
    }
}

/// Les conteneurs du schéma exigent au moins un bloc.
fn ensure_content<P: XmlFragment>(txn: &mut yrs::TransactionMut, el: &P) {
    if el.len(txn) == 0 {
        el.push_back(txn, XmlElementPrelim::empty("paragraph"));
    }
}

fn write_item<P: XmlFragment>(txn: &mut yrs::TransactionMut, li: &P, blocks: &[Block]) {
    write_blocks(txn, li, blocks);
    ensure_content(txn, li);
}

// ---------------------------------------------------------------------------
// Yjs -> Markdown
// ---------------------------------------------------------------------------

fn attr_str<T: ReadTxn>(txn: &T, el: &yrs::XmlElementRef, name: &str) -> Option<String> {
    el.get_attribute(txn, name).map(|o| o.to_string(txn))
}

/// Morceau de texte en ligne, avant d'écrire ses marques : une marque reste ouverte par-dessus une formule quand le
/// texte de part et d'autre la porte. Dans l'éditeur, une formule ne porte aucune marque (y-tiptap ne garde que celles
/// du texte) ; relire `**Cas $n=0$.**` doit pourtant redonner ce qui a été écrit.
enum Piece {
    Text(String, HashMap<&'static str, Option<String>>),
    Math(String),
    /// Fin de ligne, mention… : ferme les marques.
    Raw(String),
}

/// Marques, de la plus extérieure à la plus intérieure.
const ORDER: [&str; 5] = ["link", "strike", "italic", "bold", "code"];

fn text_pieces<T: ReadTxn>(txn: &T, t: &yrs::XmlTextRef, out: &mut Vec<Piece>) {
    for d in t.diff(txn, |_| ()) as Vec<Diff<()>> {
        let text = d.insert.to_string(txn);
        if text.is_empty() {
            continue;
        }
        let mut marks = HashMap::new();
        for (k, v) in d.attributes.iter().flat_map(|a| a.iter()) {
            let Some(name) = ORDER.iter().find(|n| k.split("--").next() == Some(**n)) else { continue };
            let href = match v {
                Any::Map(m) => match m.get("href") {
                    Some(Any::String(h)) => Some(h.to_string()),
                    _ => None,
                },
                _ => None,
            };
            if *name != "link" || href.is_some() {
                marks.insert(*name, href);
            }
        }
        out.push(Piece::Text(text, marks));
    }
}

fn render_pieces(ps: &[Piece], k: usize) -> String {
    if k == ORDER.len() {
        return ps.iter().map(|p| match p { Piece::Text(t, _) => t.clone(), Piece::Math(m) => format!("${m}$"), Piece::Raw(r) => r.clone() }).collect();
    }
    let own = |p: &Piece| match p {
        Piece::Text(_, m) => m.get(ORDER[k]).cloned(),
        _ => None,
    };
    // Une formule prend la marque de ses voisins quand les deux la portent.
    let keys: Vec<Option<Option<String>>> = (0..ps.len())
        .map(|i| match ps[i] {
            Piece::Math(_) => {
                let before = ps[..i].iter().rev().find(|p| !matches!(p, Piece::Math(_))).map(own).unwrap_or(None);
                let after = ps[i + 1..].iter().find(|p| !matches!(p, Piece::Math(_))).map(own).unwrap_or(None);
                if before.is_some() && before == after { before } else { None }
            }
            ref p => own(p),
        })
        .collect();
    let mut out = String::new();
    let mut i = 0;
    while i < ps.len() {
        let mut j = i + 1;
        while j < ps.len() && keys[j] == keys[i] {
            j += 1;
        }
        let inner = render_pieces(&ps[i..j], k + 1);
        match &keys[i] {
            Some(href) if !inner.trim().is_empty() => {
                let start = inner.len() - inner.trim_start().len();
                let end = inner.trim_end().len();
                let core = &inner[start..end];
                let wrapped = match ORDER[k] {
                    "link" => format!("[{core}]({})", href.clone().unwrap_or_default()),
                    "strike" => format!("~~{core}~~"),
                    "italic" => format!("*{core}*"),
                    "bold" => format!("**{core}**"),
                    _ => format!("`{core}`"),
                };
                out.push_str(&inner[..start]);
                out.push_str(&wrapped);
                out.push_str(&inner[end..]);
            }
            _ => out.push_str(&inner),
        }
        i = j;
    }
    out
}

fn render_inline<T: ReadTxn>(txn: &T, node: &impl XmlFragment) -> String {
    let mut ps = Vec::new();
    for child in node.children(txn) {
        match child {
            XmlOut::Text(t) => text_pieces(txn, &t, &mut ps),
            XmlOut::Element(e) => ps.push(match e.tag().as_ref() {
                "mathInline" => Piece::Math(plain(txn, &e)),
                "hardBreak" => Piece::Raw("  \n".into()),
                // Lien vers une page, affiché avec son titre actuel : lu comme un lien ordinaire.
                "pageMention" => Piece::Raw(format!("[{}]({})", attr_str(txn, &e, "label").unwrap_or_default(), attr_str(txn, &e, "href").unwrap_or_default())),
                "mention" => Piece::Raw(format!("@{}", attr_str(txn, &e, "label").unwrap_or_default())),
                other => {
                    let inner = plain(txn, &e);
                    Piece::Raw(format!("[{other}{}]", if inner.is_empty() { String::new() } else { format!(": {inner}") }))
                }
            }),
            XmlOut::Fragment(_) => {}
        }
    }
    render_pieces(&ps, 0)
}

/// Texte brut d'un nœud (sans les balises de `get_string`) : sources de formules, code, diagrammes.
fn plain<T: ReadTxn>(txn: &T, node: &impl XmlFragment) -> String {
    let mut out = String::new();
    for child in node.children(txn) {
        if let XmlOut::Text(t) = child {
            for d in t.diff(txn, |_| ()) as Vec<Diff<()>> {
                out.push_str(&d.insert.to_string(txn));
            }
        }
    }
    out
}

fn indent(s: &str, pad: &str) -> String {
    s.lines().map(|l| if l.is_empty() { String::new() } else { format!("{pad}{l}") }).collect::<Vec<_>>().join("\n")
}

fn render_children<T: ReadTxn>(txn: &T, node: &impl XmlFragment) -> String {
    let mut blocks = vec![];
    for child in node.children(txn) {
        if let XmlOut::Element(e) = child {
            let s = render_block(txn, &e);
            if !s.trim().is_empty() {
                blocks.push(s);
            }
        }
    }
    blocks.join("\n\n")
}

fn render_block<T: ReadTxn>(txn: &T, e: &yrs::XmlElementRef) -> String {
    match e.tag().as_ref() {
        "paragraph" => render_inline(txn, e),
        "heading" => {
            let n: usize = attr_str(txn, e, "level").and_then(|l| l.parse::<f64>().ok()).map(|f| f as usize).unwrap_or(1).clamp(1, 6);
            format!("{} {}", "#".repeat(n), render_inline(txn, e))
        }
        "bulletList" | "orderedList" | "taskList" => {
            let tag = e.tag().to_string();
            let mut out = vec![];
            for (n, child) in e.children(txn).enumerate() {
                if let XmlOut::Element(li) = child {
                    let body = render_children(txn, &li).replace("\n\n", "\n");
                    let marker = match tag.as_str() {
                        "orderedList" => format!("{}. ", n + 1),
                        "taskList" => format!("- [{}] ", if attr_str(txn, &li, "checked").as_deref() == Some("true") { "x" } else { " " }),
                        _ => "- ".to_string(),
                    };
                    let pad = " ".repeat(marker.len());
                    let mut lines = body.lines();
                    let first = lines.next().unwrap_or("");
                    let rest: Vec<&str> = lines.collect();
                    out.push(if rest.is_empty() { format!("{marker}{first}") } else { format!("{marker}{first}\n{}", indent(&rest.join("\n"), &pad)) });
                }
            }
            out.join("\n")
        }
        "blockquote" => indent(&render_children(txn, e), "> "),
        "notice" => {
            let kind = attr_str(txn, e, "type").unwrap_or_else(|| "info".into());
            // Première ligne toute en gras : relue comme titre, la forme sous laquelle elle a pu être écrite.
            let blocks: Vec<yrs::XmlElementRef> = e.children(txn).filter_map(|c| if let XmlOut::Element(c) = c { Some(c) } else { None }).collect();
            let title = blocks.first().filter(|b| b.tag().as_ref() == "paragraph").map(|b| render_inline(txn, b)).and_then(|t| {
                let inner = t.strip_prefix("**")?.strip_suffix("**")?;
                (!inner.is_empty() && !inner.contains("**") && !inner.contains('\n')).then(|| inner.to_string())
            });
            let rest = |skip: usize| blocks.iter().skip(skip).map(|b| render_block(txn, b)).filter(|s| !s.trim().is_empty()).collect::<Vec<_>>().join("\n\n");
            match title {
                Some(t) => format!(":::{kind} {t}\n{}\n:::", rest(1)),
                None => format!(":::{kind}\n{}\n:::", rest(0)),
            }
        }
        "toggle" => {
            let (mut title, mut inner) = (String::new(), String::new());
            for c in e.children(txn) {
                match c {
                    XmlOut::Element(c) if c.tag().as_ref() == "toggleSummary" => title = render_inline(txn, &c).replace('\n', " "),
                    XmlOut::Element(c) => inner = render_children(txn, &c),
                    _ => {}
                }
            }
            let word = if attr_str(txn, e, "open").as_deref() == Some("false") { "details" } else { "details-open" };
            format!("{}\n{inner}\n:::", format!(":::{word} {title}").trim_end())
        }
        "codeBlock" => format!("```{}\n{}\n```", attr_str(txn, e, "language").unwrap_or_default(), plain(txn, e)),
        "horizontalRule" => "---".to_string(),
        "mathBlock" => format!("$$\n{}\n$$", plain(txn, e)),
        "mermaid" => format!("```{}\n{}\n```", if attr_str(txn, e, "engine").as_deref() == Some("d2") { "d2" } else { "mermaid" }, plain(txn, e)),
        "graph" => format!("```looty-graph\n{}\n```", plain(txn, e)),
        "table" => {
            let mut rows = vec![];
            for tr in e.children(txn) {
                if let XmlOut::Element(tr) = tr {
                    let cells: Vec<String> = tr
                        .children(txn)
                        .filter_map(|c| if let XmlOut::Element(c) = c { Some(render_children(txn, &c).replace('\n', " ").replace('|', "\\|")) } else { None })
                        .collect();
                    rows.push(format!("| {} |", cells.join(" | ")));
                }
            }
            if rows.len() > 1 {
                let n = rows[0].matches(" | ").count() + 1;
                rows.insert(1, format!("|{}", " --- |".repeat(n)));
            }
            rows.join("\n")
        }
        other => format!("[bloc non textuel : {other}]"),
    }
}

// ---------------------------------------------------------------------------
// API publique : état Yjs <-> Markdown
// ---------------------------------------------------------------------------

fn new_doc() -> Doc {
    Doc::with_options(Options { offset_kind: OffsetKind::Utf16, ..Options::default() })
}

fn load(state: &[u8]) -> Result<Doc, String> {
    let doc = new_doc();
    if !state.is_empty() {
        let update = Update::decode_v1(state).map_err(|e| e.to_string())?;
        doc.transact_mut().apply_update(update).map_err(|e| e.to_string())?;
    }
    Ok(doc)
}

/// Markdown d'un état Yjs de page.
pub fn state_to_markdown(state: &[u8]) -> Result<String, String> {
    let doc = load(state)?;
    let frag = doc.get_or_insert_xml_fragment(FRAGMENT);
    let txn = doc.transact();
    Ok(render_children(&txn, &frag))
}

/// Texte approximatif de l'ancien HTML (pages jamais ouvertes dans l'éditeur).
pub fn html_to_text(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    let mut tag = String::new();
    for c in html.chars() {
        match c {
            '<' => {
                in_tag = true;
                tag.clear();
            }
            '>' if in_tag => {
                in_tag = false;
                let t = tag.trim_start_matches('/').split_whitespace().next().unwrap_or("").to_lowercase();
                if matches!(t.as_str(), "p" | "div" | "br" | "li" | "h1" | "h2" | "h3" | "h4" | "tr") {
                    out.push('\n');
                }
            }
            _ if in_tag => tag.push(c),
            _ => out.push(c),
        }
    }
    out.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ").replace("&quot;", "\"").replace("&#39;", "'")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Append,
    Replace,
}

/// Applique du Markdown à un état Yjs ; renvoie le nouvel état complet.
pub fn apply_markdown(state: &[u8], op: Op, md: &str) -> Result<Vec<u8>, String> {
    apply_blocks(state, op, &parse_markdown(md))
}

/// Applique des blocs à un état Yjs ; renvoie le nouvel état complet.
pub fn apply_blocks(state: &[u8], op: Op, blocks: &[Block]) -> Result<Vec<u8>, String> {
    let doc = load(state)?;
    let frag = doc.get_or_insert_xml_fragment(FRAGMENT);
    {
        let mut txn = doc.transact_mut();
        match op {
            Op::Replace => {
                let n = frag.len(&txn);
                if n > 0 {
                    frag.remove_range(&mut txn, 0, n);
                }
            }
            Op::Append => {
                // Le paragraphe vide final (nœud de fin de l'éditeur) est remplacé par l'ajout.
                let n = frag.len(&txn);
                if n > 0 {
                    if let Some(XmlOut::Element(last)) = frag.get(&txn, n - 1) {
                        if last.tag().as_ref() == "paragraph" && last.len(&txn) == 0 {
                            frag.remove_range(&mut txn, n - 1, 1);
                        }
                    }
                }
            }
        }
        write_blocks(&mut txn, &frag, blocks);
        if frag.len(&txn) == 0 {
            frag.push_back(&mut txn, XmlElementPrelim::empty("paragraph"));
        }
    }
    let txn = doc.transact();
    Ok(txn.encode_state_as_update_v1(&StateVector::default()))
}

/// Pourquoi un passage n'a pas été corrigé.
#[derive(Debug, PartialEq, Eq)]
pub enum EditError {
    NotFound,
    /// Trouvé plusieurs fois : le passage ne dit pas lequel corriger.
    Several(usize),
    /// Le passage touche un bloc ou une mise en forme que le Markdown ne sait pas réécrire.
    NotText,
    Yjs(String),
}

/// Blocs du document que touche un passage, présent une seule fois : (premier, dernier, leur Markdown, place du
/// passage dedans).
fn locate<T: ReadTxn>(txn: &T, frag: &yrs::XmlFragmentRef, old: &str) -> Result<(u32, u32, String, usize), EditError> {
    let mut md = String::new();
    // Rang et étendue de chaque bloc dans le Markdown rendu (mêmes règles que `render_children`).
    let mut spans: Vec<(u32, usize, usize)> = Vec::new();
    for (i, child) in (0u32..).zip(frag.children(txn)) {
        let XmlOut::Element(e) = child else { continue };
        let text = render_block(txn, &e);
        if text.trim().is_empty() {
            continue;
        }
        if !md.is_empty() {
            md.push_str("\n\n");
        }
        let start = md.len();
        md.push_str(&text);
        spans.push((i, start, md.len()));
    }
    let found: Vec<usize> = if old.trim().is_empty() { vec![] } else { md.match_indices(old).map(|(i, _)| i).collect() };
    let start = match found.as_slice() {
        [] => return Err(EditError::NotFound),
        [one] => *one,
        more => return Err(EditError::Several(more.len())),
    };
    let touched: Vec<&(u32, usize, usize)> = spans.iter().filter(|(_, a, b)| *a < start + old.len() && start < *b).collect();
    let (Some(first), Some(last)) = (touched.first(), touched.last()) else { return Err(EditError::NotFound) };
    Ok((first.0, last.0, md[first.1..last.2].to_string(), start - first.1))
}

/// Ajoute une image, après le bloc qui contient `after` ou à la fin. Aucun autre bloc n'est récrit.
pub fn insert_image(state: &[u8], src: &str, alt: &str, after: Option<&str>) -> Result<Vec<u8>, EditError> {
    let doc = load(state).map_err(EditError::Yjs)?;
    let frag = doc.get_or_insert_xml_fragment(FRAGMENT);
    let at = {
        let txn = doc.transact();
        match after {
            Some(t) => locate(&txn, &frag, t.trim_matches('\n'))?.1 + 1,
            None => frag.len(&txn),
        }
    };
    let mut txn = doc.transact_mut();
    let el = frag.insert(&mut txn, at, XmlElementPrelim::empty("image"));
    el.insert_attribute(&mut txn, "src", src);
    el.insert_attribute(&mut txn, "alt", alt);
    Ok(txn.encode_state_as_update_v1(&StateVector::default()))
}

/// Remplace un passage du Markdown d'une page (celui de `state_to_markdown`), une seule fois. Seuls les blocs que le passage
/// touche sont réécrits : images, tableaux de tâches ou commentaires du reste de la page ne bougent pas.
pub fn edit_passage(state: &[u8], old: &str, new: &str) -> Result<Vec<u8>, EditError> {
    let doc = load(state).map_err(EditError::Yjs)?;
    let frag = doc.get_or_insert_xml_fragment(FRAGMENT);
    let old = old.trim_matches('\n');
    let (first, last, segment, at) = {
        let txn = doc.transact();
        let (first, last, segment, at) = locate(&txn, &frag, old)?;
        let faithful = (first..=last).filter_map(|i| frag.get(&txn, i)).all(|n| matches!(n, XmlOut::Element(e) if html::writable(&txn, &e)));
        if !faithful {
            return Err(EditError::NotText);
        }
        (first, last, segment, at)
    };
    let text = format!("{}{new}{}", &segment[..at], &segment[at + old.len()..]);
    let blocks = parse_markdown(&text);
    let mut txn = doc.transact_mut();
    frag.remove_range(&mut txn, first, last - first + 1);
    write_blocks_at(&mut txn, &frag, first, &blocks);
    if frag.len(&txn) == 0 {
        frag.push_back(&mut txn, XmlElementPrelim::empty("paragraph"));
    }
    Ok(txn.encode_state_as_update_v1(&StateVector::default()))
}

// ---------------------------------------------------------------------------
// Différences
// ---------------------------------------------------------------------------

/// Différence ligne à ligne (plus longue sous-suite commune) : (« + », « - » ou « » , ligne).
pub fn diff_lines(before: &str, after: &str) -> Vec<(char, String)> {
    let a: Vec<&str> = before.lines().collect();
    let b: Vec<&str> = after.lines().collect();
    let (n, m) = (a.len(), b.len());
    let mut lcs = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if a[i] == b[j] { lcs[i + 1][j + 1] + 1 } else { lcs[i + 1][j].max(lcs[i][j + 1]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = vec![];
    while i < n && j < m {
        if a[i] == b[j] {
            out.push((' ', a[i].to_string()));
            i += 1;
            j += 1;
        } else if lcs[i + 1][j] >= lcs[i][j + 1] {
            out.push(('-', a[i].to_string()));
            i += 1;
        } else {
            out.push(('+', b[j].to_string()));
            j += 1;
        }
    }
    out.extend(a[i..].iter().map(|l| ('-', l.to_string())));
    out.extend(b[j..].iter().map(|l| ('+', l.to_string())));
    out
}

/// Résumé de `SYNTAX_GUIDE` pour la description des outils MCP qui écrivent une page : tous les clients ne
/// montrent pas les instructions du serveur au modèle.
pub const SYNTAX_SUMMARY: &str = "Markdown: headings, lists, task lists, GitHub tables, fenced code, callouts (`:::info` ... `:::`), folded blocks (`:::details Title` ... `:::`), LaTeX (`$x^2$` inline, `$$` on its own lines for blocks), ```mermaid and ```d2 diagrams, ```looty-graph graphs. No images, embeds or HTML.";

/// Images d'une page dans l'ordre de lecture : (adresse, texte de remplacement).
pub fn images(state: &[u8]) -> Result<Vec<(String, String)>, String> {
    fn walk<T: ReadTxn>(txn: &T, node: &impl XmlFragment, out: &mut Vec<(String, String)>, depth: usize) {
        for c in node.children(txn) {
            let XmlOut::Element(e) = c else { continue };
            if e.tag().as_ref() == "image" {
                out.push((attr_str(txn, &e, "src").unwrap_or_default(), attr_str(txn, &e, "alt").unwrap_or_default()));
            } else if depth < 100 {
                walk(txn, &e, out, depth + 1);
            }
        }
    }
    let doc = load(state)?;
    let frag = doc.get_or_insert_xml_fragment(FRAGMENT);
    let mut out = vec![];
    walk(&doc.transact(), &frag, &mut out, 0);
    Ok(out)
}

/// Fichiers envoyés cités par un `![texte](uploads/…)` resté tel quel dans le texte, après un import.
fn written_links(text: &str) -> Vec<(&'static str, String, String)> {
    text.match_indices("](")
        .filter_map(|(i, _)| {
            let src = text[i + 2..].split(')').next().filter(|s| s.contains("uploads/") && text[i + 2 + s.len()..].starts_with(')'))?;
            let name = text[..i].rsplit('[').next().unwrap_or("");
            Some(("link", src.trim().to_string(), name.to_string()))
        })
        .collect()
}

/// PDF et dessins d'une page, dans l'ordre : (genre, adresse du PDF ou scène du dessin, nom). Les liens du texte vers
/// un fichier envoyé sont en `link` (adresse, texte du lien) : à l'appelant de dire lesquels il lit.
pub fn attachments(state: &[u8]) -> Result<Vec<(&'static str, String, String)>, String> {
    fn walk<T: ReadTxn>(txn: &T, node: &impl XmlFragment, out: &mut Vec<(&'static str, String, String)>, depth: usize) {
        for c in node.children(txn) {
            let e = match c {
                XmlOut::Element(e) => e,
                XmlOut::Text(t) => {
                    for d in t.diff(txn, |_| ()) as Vec<Diff<()>> {
                        let href = d.attributes.iter().flat_map(|a| a.iter()).find(|(k, _)| k.starts_with("link")).and_then(|(_, v)| match v {
                            Any::Map(m) => match m.get("href") {
                                Some(Any::String(h)) => Some(h.to_string()),
                                _ => None,
                            },
                            _ => None,
                        });
                        let text = d.insert.to_string(txn);
                        match href {
                            Some(h) if h.contains("uploads/") => out.push(("link", h, text)),
                            Some(_) => {}
                            None => out.extend(written_links(&text)),
                        }
                    }
                    continue;
                }
                XmlOut::Fragment(_) => continue,
            };
            match e.tag().as_ref() {
                "pdfEmbed" => out.push(("pdf", attr_str(txn, &e, "src").unwrap_or_default(), attr_str(txn, &e, "name").unwrap_or_default())),
                "excalidraw" => out.push(("drawing", attr_str(txn, &e, "scene").unwrap_or_default(), String::new())),
                _ if depth < 100 => walk(txn, &e, out, depth + 1),
                _ => {}
            }
        }
    }
    let doc = load(state)?;
    let frag = doc.get_or_insert_xml_fragment(FRAGMENT);
    let mut out = vec![];
    walk(&doc.transact(), &frag, &mut out, 0);
    Ok(out)
}

/// Les mêmes, dans un ancien HTML.
pub fn html_attachments(html: &str) -> Vec<(&'static str, String, String)> {
    let toks = html::tokenize(html);
    toks.iter()
        .enumerate()
        .flat_map(|(i, t)| {
            let (name, a) = match t {
                html::Tok::Open(name, a) => (name, a),
                html::Tok::Text(s) => return written_links(s),
                _ => return vec![],
            };
            let link = || {
                let href = html::attr(a, "href").filter(|h| h.contains("uploads/"))?;
                let text = toks.get(i + 1).and_then(|t| if let html::Tok::Text(s) = t { Some(s.clone()) } else { None }).unwrap_or_default();
                Some(("link", href.to_string(), text))
            };
            match html::attr(a, "data-type") {
                Some("pdf") => Some(("pdf", html::attr(a, "data-src").unwrap_or("").to_string(), html::attr(a, "data-name").unwrap_or("").to_string())),
                Some("excalidraw") => Some(("drawing", html::attr(a, "data-scene").unwrap_or("").to_string(), String::new())),
                _ if name == "a" => link(),
                _ => None,
            }
            .into_iter()
            .collect()
        })
        .collect()
}

/// Les mêmes, dans un ancien HTML.
pub fn html_images(html: &str) -> Vec<(String, String)> {
    html::tokenize(html).into_iter().filter_map(|t| if let html::Tok::Open(n, a) = t { (n == "img").then(|| (html::attr(&a, "src").unwrap_or("").to_string(), html::attr(&a, "alt").unwrap_or("").to_string())) } else { None }).collect()
}

/// Syntaxe acceptée par les pages, donnée au modèle : invite système de l'Assistant et outil MCP
/// `page_writing_guide` (une seule source, ADR 0027).
pub const SYNTAX_GUIDE: &str = "\
Page content is Markdown. Supported syntax (anything else is plain text):
- Headings `# ` to `###### `, paragraphs, **bold**, *italic*, ~~strike~~, `inline code`, [links](https://...).
- Lists: `- item`, `1. item`, task lists `- [ ] todo` / `- [x] done`; nest with 2-space indentation.
- `> quote`, `---` rule, fenced code blocks with a language (```python).
- Tables in GitHub style (`| a | b |` then `| --- | --- |`), one line per row, no block content in cells.
- Callouts: `:::info`, `:::success`, `:::warning` or `:::tip` on its own line, content, then `:::`. A title may follow the type (`:::tip Theorem`): it is shown in bold at the top of the callout.
- Folded blocks, to hide the answer of an exercise for example: `:::details Title`, content, then `:::` (`:::details-open Title` starts unfolded). Callouts and folded blocks can be nested, each with its own closing `:::`.
- Links to another page: `[title](/w/<workspace id>/doc/<page id>)`. In a published portal such a link leads to the page if it is in the portal too, otherwise only its text stays.
- A formula cannot be part of a link's text (only the text around it is clickable): put it after the link.
- Maths in LaTeX: inline `$x^2$` (no space after the opening or before the closing `$`), block `$$` on its own lines, or a ```math fence. Never put maths in code spans.
- Diagrams: a ```mermaid fence (flowcharts, sequence, Gantt...), a ```d2 fence (architecture: nested containers, services, databases; colours come from the workspace style, images of other sites are not shown) or a ```looty-graph fence for weighted/undirected graphs, one line per node or edge: `s : Source`, `s -> t : 3/5`, `a -- b : 2`, a trailing `*` highlights; positions are optional (`s : Source @ 0 100`).
- Not supported in the text: images (an MCP client has add_image_to_page), embeds, boards, comments. Existing ones appear as `[bloc non textuel : ...]` when reading: never rewrite them, prefer `append`.";

/// Document avec un bloc que le module ne sait pas écrire en HTML (ici un dessin Excalidraw).
#[cfg(any(test, feature = "test-helpers"))]
pub fn state_with_unknown_block() -> Vec<u8> {
    let doc = new_doc();
    let frag = doc.get_or_insert_xml_fragment(FRAGMENT);
    {
        let mut txn = doc.transact_mut();
        frag.push_back(&mut txn, XmlElementPrelim::empty("excalidraw"));
    }
    let txn = doc.transact();
    txn.encode_state_as_update_v1(&StateVector::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(md: &str) -> String {
        let state = apply_markdown(&[], Op::Replace, md).unwrap();
        state_to_markdown(&state).unwrap()
    }

    #[test]
    fn a_list_continued_after_a_wide_space_is_kept() {
        for space in ["\u{a0}", " \u{a0}", "\u{3000}", " \u{2009}\u{3000}"] {
            let out = roundtrip(&format!("- premier\n{space}suite\n- second"));
            assert!(out.contains("premier") && out.contains("suite") && out.contains("second"), "{space:?}: {out}");
        }
    }

    #[test]
    fn headings_lists_and_marks_roundtrip() {
        let md = "# Titre\n\nUn **gras**, un *italique* et du `code`.\n\n- a\n- b\n\n1. un\n2. deux\n\n- [x] fait\n- [ ] à faire";
        assert_eq!(roundtrip(md), md);
    }

    #[test]
    fn folded_blocks_roundtrip_nested_and_closed_by_default() {
        let md = "## Exercice\n\n:::details Correction de $x^2$\nD'abord :\n\n:::tip\nune astuce\n:::\n\n```text\n:::\n```\n\nFin\n:::\n\nAprès\n\n:::details-open Plan\n- a\n:::";
        assert_eq!(roundtrip(md), md);
        let state = apply_markdown(&[], Op::Replace, md).unwrap();
        let html = state_to_html(&state).unwrap();
        assert!(html.contains("<details data-type=\"toggle\"><summary>Correction de ") && html.contains("<details open=\"\" data-type=\"toggle\"><summary>Plan</summary><div data-type=\"toggle-content\"><ul>"), "{html}");
        assert_eq!(state_to_markdown(&blocks_to_state(&html_to_blocks(&html).unwrap())).unwrap(), md);
        // Jamais fermé : tout ce qui suit est dedans, rien n'est perdu.
        assert_eq!(roundtrip(":::details A\nun\n:::info\ndeux\n:::\ntrois"), ":::details A\nun\n\n:::info\ndeux\n:::\n\ntrois\n:::");
    }

    #[test]
    fn maths_diagrams_and_callouts_roundtrip() {
        let md = "Soit $x^2$ ici.\n\n$$\n\\int_0^1 x\\,dx\n$$\n\n```mermaid\ngraph TD\nA-->B\n```\n\n```d2\nweb -> srv.api: HTTPS\n```\n\n```looty-graph\ns -> t : 3/5\n```\n\n:::warning\nattention\n:::";
        assert_eq!(roundtrip(md), md);
    }

    #[test]
    fn a_d2_diagram_is_a_diagram_block_with_its_language() {
        let state = apply_markdown(&[], Op::Replace, "```d2\na -> b\n```").unwrap();
        let html = state_to_html(&state).unwrap();
        assert_eq!(html, "<div data-type=\"mermaid\" data-engine=\"d2\"><pre>a -&gt; b</pre></div>");
        assert_eq!(state_to_markdown(&blocks_to_state(&html_to_blocks(&html).unwrap())).unwrap(), "```d2\na -> b\n```");
        assert_eq!(readable(&html).0, "```d2\na -> b\n```");
    }

    #[test]
    fn deep_nesting_is_flattened_instead_of_exhausting_the_stack() {
        for md in ["- ".repeat(50_000) + "x", "> ".repeat(50_000) + "x", "1. ".repeat(50_000) + "x", "- [ ] ".repeat(20_000) + "x"] {
            let state = apply_markdown(&[], Op::Replace, &md).unwrap();
            state_to_markdown(&state).unwrap();
            state_to_html(&state).unwrap();
        }
    }

    #[test]
    fn currency_is_not_maths_and_links_survive() {
        let md = "Coûte 5 $ ou 6 $ ; voir [le site](https://example.org).";
        assert_eq!(roundtrip(md), md);
    }

    #[test]
    fn tables_and_code_roundtrip() {
        let md = "| a | b |\n| --- | --- |\n| 1 | 2 |\n\n```python\nprint(1)\n```";
        assert_eq!(roundtrip(md), md);
    }

    #[test]
    fn append_keeps_existing_content_and_replace_drops_it() {
        let s1 = apply_markdown(&[], Op::Replace, "premier").unwrap();
        let s2 = apply_markdown(&s1, Op::Append, "second").unwrap();
        assert_eq!(state_to_markdown(&s2).unwrap(), "premier\n\nsecond");
        let s3 = apply_markdown(&s2, Op::Replace, "seul").unwrap();
        assert_eq!(state_to_markdown(&s3).unwrap(), "seul");
    }

    #[test]
    fn generated_html_converts_back_to_the_same_markdown() {
        let md = "# Titre\n\nUn **gras**, *italique*, `code`, ~~barré~~ et $x^2$ avec [lien](https://e.org).\n\n- a\n- b\n\n1. un\n2. deux\n\n> cité\n\n:::warning\nattention\n:::\n\n```python\nprint(1 < 2)\n```\n\n$$\n\\int x\n$$\n\n```mermaid\ngraph TD\nA-->B\n```\n\n---";
        let html = state_to_html(&apply_markdown(&[], Op::Replace, md).unwrap()).unwrap();
        let back = blocks_to_state(&html_to_blocks(&html).unwrap_or_else(|e| panic!("{e}: {html}")));
        assert_eq!(state_to_markdown(&back).unwrap(), md, "{html}");
    }

    #[test]
    fn html_copy_refuses_documents_with_unknown_blocks() {
        let s = state_with_unknown_block();
        assert!(state_to_html(&s).is_err());
        let s = apply_markdown(&s, Op::Append, "texte").unwrap();
        assert!(state_to_html(&s).is_err());
    }

    #[test]
    fn quoted_attribute_values_may_contain_a_closing_angle_bracket() {
        let b = html_to_blocks("<p>voir <a href=\"/x?a>b\">lien</a></p>").unwrap();
        assert_eq!(state_to_markdown(&blocks_to_state(&b)).unwrap(), "voir [lien](/x?a>b)");
    }

    #[test]
    fn legacy_html_with_entities_and_unsupported_tags() {
        let b = html_to_blocks("<p>a &amp; b &lt;c&gt; &#233;</p>").unwrap();
        assert_eq!(state_to_markdown(&blocks_to_state(&b)).unwrap(), "a & b <c> é");
        for bad in ["<p><img src=x></p>", "<details><p>x</p></details>", "<p style=\"text-align: center\">x</p>", "<p><span data-comment-id=\"1\">x</span></p>", "<p>x</div>"] {
            assert!(html_to_blocks(bad).is_err(), "{bad}");
        }
        assert!(html_to_blocks("  ").unwrap().is_empty());
    }

    #[test]
    fn diff_marks_changed_lines() {
        let d = diff_lines("a\nb\nc", "a\nx\nc");
        assert_eq!(d, vec![(' ', "a".into()), ('-', "b".into()), ('+', "x".into()), (' ', "c".into())]);
    }
}
