//! Le HTML d'une page, préparé pour un portail (ADR 0028) : ce qui vient de l'espace et ne doit pas
//! être montré est retiré à la publication ; les liens internes deviennent `portal:<clé>`, résolus à la lecture.

use lol_html::{doc_comments, element, html_content::Element, rewrite_str, RewriteStrSettings};
use serde::Serialize;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// Ce qui a été retiré ou change pour le visiteur : dit dans l'aperçu de publication.
#[derive(Serialize, Default, Clone, Debug, PartialEq)]
pub struct Notes {
    /// Tableaux de tâches et agendas insérés, retirés.
    pub boards: u32,
    pub agendas: u32,
    /// Personnes mentionnées : leur nom reste en texte.
    pub mentions: u32,
    /// Liens vers un document absent du portail, devenus du texte.
    pub links: u32,
    /// Contenus externes, chargés seulement après un clic.
    pub external: u32,
    /// Images ou fichiers introuvables.
    pub missing: u32,
    /// Éléments de l'espace insérés dans une présentation, retirés.
    pub embeds: u32,
    /// Fichiers rendus lisibles avec le document : ceux d'un site, ou d'un notebook que le visiteur peut exécuter.
    pub site_files: u32,
    pub run_files: u32,
    /// Le projet n'a pas encore de PDF.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_pdf: bool,
}

/// Documents publiés, par identifiant de l'espace : page, entraînement, projet porté par une page.
#[derive(Default)]
pub struct LinkMap {
    pub keys: HashMap<Uuid, String>,
    pub base_url: String,
}

#[derive(Debug, PartialEq)]
enum Href {
    /// Lien gardé tel quel (adresse extérieure, ancre, fichier envoyé, autre page publique).
    Keep,
    To(String),
    Flatten,
}

impl LinkMap {
    /// Le lien reste tel quel hors de l'espace (adresse extérieure, ancre, fichier).
    pub fn keeps(&self, href: &str) -> bool {
        self.resolve(href) == Href::Keep
    }

    /// Adresse de l'espace, à coup sûr : dans du Markdown, `f[a](b)` peut être une formule.
    fn leads_inside(&self, href: &str) -> bool {
        let base = self.base_url.trim_end_matches('/');
        (href.starts_with('/') || (!base.is_empty() && href.starts_with(base))) && !self.keeps(href)
    }

    /// Cible d'un lien écrit dans un document de l'espace.
    fn resolve(&self, href: &str) -> Href {
        let h = href.trim();
        if h.starts_with('#') || h.to_ascii_lowercase().starts_with("mailto:") {
            return Href::Keep;
        }
        let base = self.base_url.trim_end_matches('/');
        let local = match h.strip_prefix(base).filter(|r| !base.is_empty() && (r.is_empty() || r.starts_with(['/', '?', '#']))) {
            Some(r) => r,
            None if h.starts_with('/') && !h.starts_with("//") => h,
            None => {
                let l = h.to_ascii_lowercase();
                return if l.starts_with("http://") || l.starts_with("https://") || l.starts_with("//") { Href::Keep } else { Href::Flatten };
            }
        };
        let (path, hash) = match local.split_once('#') {
            Some((p, a)) => (p, format!("#{a}")),
            None => (local, String::new()),
        };
        let path = path.split('?').next().unwrap_or("");
        let seg: Vec<&str> = path.trim_matches('/').split('/').collect();
        match seg.as_slice() {
            ["uploads", _] | ["public", _] | ["p", ..] | ["pages", ..] => Href::Keep,
            ["w", _, "doc" | "read" | "study" | "projects" | "present", id] => match Uuid::parse_str(id).ok().and_then(|id| self.keys.get(&id)) {
                Some(k) => Href::To(format!("portal:{k}{hash}")),
                None => Href::Flatten,
            },
            _ => Href::Flatten,
        }
    }
}

fn is_external(url: &str) -> bool {
    let l = url.trim().to_ascii_lowercase();
    l.starts_with("http://") || l.starts_with("https://") || l.starts_with("//")
}

/// Fichier de Looty (`/uploads/…`), relatif ou à l'adresse de l'instance.
fn is_upload(url: &str, base: &str) -> bool {
    let base = base.trim_end_matches('/');
    let u = url.trim();
    u.starts_with("/uploads/") || (!base.is_empty() && u.strip_prefix(base).is_some_and(|r| r.starts_with("/uploads/")))
}

/// HTML prêt à être figé, et ce qui a changé. Un HTML illisible donne un texte vide plutôt qu'une fuite.
pub fn freeze(html: &str, links: &LinkMap) -> (String, Notes) {
    let notes = RefCell::new(Notes::default());
    let link = |el: &mut Element| {
        let href = el.get_attribute("href").unwrap_or_default();
        let page = el.get_attribute("data-type").as_deref() == Some("page-mention");
        match links.resolve(&href) {
            Href::Keep if !page => {}
            Href::To(k) => {
                for a in ["data-type", "data-page-id", "class", "target"] {
                    el.remove_attribute(a);
                }
                el.set_attribute("href", &k)?;
            }
            _ => {
                notes.borrow_mut().links += 1;
                el.remove_and_keep_content();
            }
        }
        Ok(())
    };
    let out = rewrite_str(
        html,
        RewriteStrSettings {
            element_content_handlers: vec![
                element!("script, style, iframe, object, embed, form", |el| {
                    el.remove();
                    Ok(())
                }),
                element!(r#"div[data-type="board-block"]"#, |el| {
                    notes.borrow_mut().boards += 1;
                    el.remove();
                    Ok(())
                }),
                element!(r#"div[data-type="agenda-block"]"#, |el| {
                    notes.borrow_mut().agendas += 1;
                    el.remove();
                    Ok(())
                }),
                element!(r#"span[data-type="mention"], span.mention"#, |el| {
                    notes.borrow_mut().mentions += 1;
                    el.remove_and_keep_content();
                    Ok(())
                }),
                element!("span[data-comment-id]", |el| {
                    el.remove_and_keep_content();
                    Ok(())
                }),
                element!(r#"div[data-type="embed"]"#, |_el| {
                    notes.borrow_mut().external += 1;
                    Ok(())
                }),
                element!(r#"div[data-type="pdf"]"#, |el| {
                    let src = el.get_attribute("data-src").unwrap_or_default();
                    if is_upload(&src, &links.base_url) {
                    } else if is_external(&src) {
                        notes.borrow_mut().external += 1;
                    } else {
                        notes.borrow_mut().missing += 1;
                        el.remove();
                    }
                    Ok(())
                }),
                element!("img", |el| {
                    let src = el.get_attribute("src").unwrap_or_default();
                    if is_upload(&src, &links.base_url) || src.starts_with("data:image/") {
                    } else if is_external(&src) && !(!links.base_url.is_empty() && src.starts_with(links.base_url.trim_end_matches('/'))) {
                        notes.borrow_mut().external += 1;
                    } else {
                        notes.borrow_mut().missing += 1;
                        el.remove();
                    }
                    Ok(())
                }),
                element!("a", link),
            ],
            document_content_handlers: vec![doc_comments!(|c| {
                c.remove();
                Ok(())
            })],
            ..RewriteStrSettings::new()
        },
    );
    match out {
        Ok(h) => (h, notes.into_inner()),
        Err(e) => {
            tracing::warn!("portal: page HTML not readable: {e}");
            (String::new(), notes.into_inner())
        }
    }
}

/// Markdown d'un entraînement : un lien vers l'espace devient son texte. Les images n'y sont jamais affichées.
pub fn freeze_markdown(src: &str, links: &LinkMap, notes: &mut Notes) -> String {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(i) = rest.find("](") {
        let (before, tail) = (&rest[..i], &rest[i + 2..]);
        let end = tail.find([')', '\n']);
        let href = end.map(|e| tail[..e].split_whitespace().next().unwrap_or(""));
        match (href, before.rfind('[')) {
            (Some(h), Some(open)) if tail.as_bytes()[end.unwrap_or(0)] == b')' && links.leads_inside(h.trim_matches(['<', '>'])) => {
                notes.links += 1;
                out.push_str(before[..open].strip_suffix('!').unwrap_or(&before[..open]));
                out.push_str(&before[open + 1..]);
                rest = &tail[end.unwrap_or(0) + 1..];
            }
            _ => {
                out.push_str(&rest[..i + 2]);
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

/// À la lecture : fichiers du contenu servis par le portail (`base/<nom>`), liens vers les éléments de la version
/// en ligne ; un élément retiré depuis la publication redevient du texte.
pub fn serve(html: &str, files: &HashSet<String>, file_base: &str, keys: &HashMap<String, String>) -> String {
    let linked = rewrite_str(
        html,
        RewriteStrSettings {
            element_content_handlers: vec![element!(r#"a[href^="portal:"]"#, |el| {
                let href = el.get_attribute("href").unwrap_or_default();
                let rest = href.strip_prefix("portal:").unwrap_or("");
                let (key, hash) = rest.split_once('#').map(|(k, a)| (k, format!("#{a}"))).unwrap_or((rest, String::new()));
                match keys.get(key) {
                    Some(url) => el.set_attribute("href", &format!("{url}{hash}"))?,
                    None => el.remove_and_keep_content(),
                }
                Ok(())
            })],
            document_content_handlers: vec![],
            ..RewriteStrSettings::new()
        },
    )
    .unwrap_or_default();
    point_uploads(&linked, files, file_base)
}

/// Remplace `/uploads/<nom>` par `<base><nom>` pour les seuls fichiers figés avec ce contenu.
pub fn point_uploads(text: &str, files: &HashSet<String>, base: &str) -> String {
    const P: &str = "/uploads/";
    let mut out = String::with_capacity(text.len() + 64);
    let mut rest = text;
    while let Some(i) = rest.find(P) {
        let tail = &rest[i + P.len()..];
        let end = tail.find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')).unwrap_or(tail.len());
        out.push_str(&rest[..i]);
        if files.contains(&tail[..end]) {
            out.push_str(base);
        } else {
            out.push_str(P);
        }
        out.push_str(&tail[..end]);
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

/// Texte brut (recherche du visiteur) : balises retirées, espaces réduits, borné.
pub fn plain(html: &str) -> String {
    // La source d'un diagramme ou d'un graphe n'est pas du texte que l'on lit.
    let html = rewrite_str(
        html,
        RewriteStrSettings {
            element_content_handlers: vec![element!(r#"div[data-type="mermaid"], div[data-type="graph"], div[data-type="embed"]"#, |el| {
                el.remove();
                Ok(())
            })],
            ..RewriteStrSettings::new()
        },
    )
    .unwrap_or_default();
    let mut out = String::with_capacity(html.len() / 2);
    let mut rest = html.as_str();
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let tail = &rest[i + 1..];
        let end = tail.find('>').unwrap_or(tail.len());
        let name = tail[..end].trim_start_matches('/').split([' ', '/']).next().unwrap_or("");
        // Une balise en ligne ne sépare pas les mots.
        if !matches!(name, "a" | "b" | "strong" | "em" | "i" | "u" | "s" | "code" | "span" | "mark" | "sub" | "sup") {
            out.push(' ');
        }
        rest = tail.get(end + 1..).unwrap_or("");
    }
    out.push_str(rest);
    let out = out.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
    out.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(400_000).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(id: Uuid) -> LinkMap {
        LinkMap { keys: HashMap::from([(id, "k1".to_string())]), base_url: "https://looty.example".into() }
    }

    #[test]
    fn workspace_only_content_is_removed() {
        let id = Uuid::from_u128(1);
        let html = r#"<p>Avant</p><!-- note --><div data-type="board-block" data-board="b1"></div><div data-type="agenda-block"></div><p><span class="mention" data-type="mention" data-id="u1" data-label="Ana">@Ana</span> et <span data-comment-id="c1" class="comment-mark">passage</span></p><iframe src="https://x"></iframe>"#;
        let (out, n) = freeze(html, &map(id));
        assert_eq!(out, "<p>Avant</p><p>@Ana et passage</p>");
        assert_eq!((n.boards, n.agendas, n.mentions), (1, 1, 1));
    }

    #[test]
    fn links_lead_to_the_portal_or_become_text() {
        let (inside, outside, ws) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(9));
        let html = format!(
            r##"<a href="/w/{ws}/doc/{inside}#suite">A</a><a href="https://looty.example/w/{ws}/read/{inside}?x=1">B</a><a href="/w/{ws}/doc/{outside}"><b>C</b></a><a data-type="page-mention" data-page-id="{outside}" href="/w/{ws}/doc/{outside}">D</a><a data-type="page-mention" data-page-id="{inside}" class="page-mention" href="/w/{ws}/doc/{inside}">E</a><a href="https://other.org/w/1">F</a><a href="/w/{ws}/board/{outside}">G</a><a href="javascript:x">H</a><a href="#t">I</a>"##
        );
        let (out, n) = freeze(&html, &map(inside));
        assert_eq!(out, r##"<a href="portal:k1#suite">A</a><a href="portal:k1">B</a><b>C</b>D<a href="portal:k1">E</a><a href="https://other.org/w/1">F</a>GH<a href="#t">I</a>"##);
        assert_eq!(n.links, 4);
        assert!(!out.contains(&outside.to_string()) && !out.contains(&ws.to_string()));
        // Un élément retiré depuis devient du texte.
        let served = serve(&out, &HashSet::new(), "", &HashMap::from([("k1".to_string(), "/p/x/cours-k1".to_string())]));
        assert!(served.starts_with(r##"<a href="/p/x/cours-k1#suite">A</a>"##));
        assert!(serve(&out, &HashSet::new(), "", &HashMap::new()).starts_with("AB<b>C</b>DE"));
    }

    #[test]
    fn images_come_from_the_portal_only() {
        let (out, n) = freeze(r#"<img src="/uploads/a.png"><img src="/api/workspaces/1/drive/files/2/download"><img src="https://x.org/y.png"><div data-type="pdf" data-src="/uploads/b.pdf"></div>"#, &map(Uuid::nil()));
        assert!(!out.contains("/api/"));
        assert_eq!((n.external, n.missing), (1, 1));
        let files = HashSet::from(["a.png".to_string()]);
        let s = serve(&out, &files, "/api/portals/site/C/items/k/a/u/", &HashMap::new());
        assert!(s.contains(r#"src="/api/portals/site/C/items/k/a/u/a.png""#), "{s}");
        // Un fichier qui n'a pas été figé garde son adresse d'origine, qui reste protégée.
        assert!(s.contains(r#"data-src="/uploads/b.pdf""#));
    }

    #[test]
    fn markdown_links_to_the_workspace_become_text() {
        let mut n = Notes::default();
        let ws = Uuid::from_u128(9);
        let md = format!("Voir [le cours](/w/{ws}/doc/{ws}), [ici](https://x.org/a) et `f[a](b` puis [fin](/w/{ws}/board/{ws})");
        assert_eq!(freeze_markdown(&md, &LinkMap::default(), &mut n), "Voir le cours, [ici](https://x.org/a) et `f[a](b` puis fin");
        assert_eq!(n.links, 2);
        assert_eq!(freeze_markdown("sans lien $a](b$", &LinkMap::default(), &mut n), "sans lien $a](b$");
    }

    #[test]
    fn plain_text_for_search() {
        assert_eq!(plain("<h1>Titre</h1><p>a &amp; <b>b</b>, c</p>"), "Titre a & b, c");
        assert_eq!(plain(r#"<p>x</p><div data-type="mermaid"><pre>flowchart LR</pre></div><p>y</p>"#), "x y");
    }
}
