//! Présentation figée pour un portail : l'état Yjs, sans les notes de la personne qui présente, sans les éléments
//! qui montrent l'espace (page, tableau, calendrier, notebook) ni les liens vers lui. Rien n'est inséré : les
//! suppressions sont ramassées par Yrs, le texte retiré ne reste pas dans l'état.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use yrs::types::text::Diff;
use yrs::types::xml::{XmlFragment, XmlOut};
use yrs::types::ToJson;
use yrs::updates::decoder::Decode;
use yrs::{Any, Doc, Map, Out, ReadTxn, StateVector, Text, Transact, TransactionMut, Update, XmlTextRef};

use super::html::{LinkMap, Notes};

pub struct Deck {
    pub state: Vec<u8>,
    pub text: String,
    pub uploads: Vec<String>,
    pub notes: Notes,
}

/// `None` : état illisible.
pub fn freeze(state: &[u8], links: &LinkMap) -> Option<Deck> {
    let doc = Doc::with_client_id(1);
    let (meta, slides, layouts) = (doc.get_or_insert_map("meta"), doc.get_or_insert_map("slides"), doc.get_or_insert_map("layouts"));
    let mut notes = Notes::default();
    let mut text = String::new();
    {
        let mut txn = doc.transact_mut();
        txn.apply_update(Update::decode_v1(state).ok()?).ok()?;
        let all: Vec<_> = slides.iter(&txn).filter_map(|(_, v)| if let Out::YMap(m) = v { Some(m) } else { None }).collect();
        for slide in all {
            match slide.get(&txn, "notes") {
                Some(Out::YText(t)) => {
                    let n = t.len(&txn);
                    if n > 0 {
                        t.remove_range(&mut txn, 0, n);
                    }
                }
                Some(_) => {
                    slide.remove(&mut txn, "notes");
                }
                None => {}
            }
            let Some(Out::YMap(elements)) = slide.get(&txn, "elements") else { continue };
            let els: Vec<(String, _)> = elements.iter(&txn).filter_map(|(k, v)| if let Out::YMap(m) = v { Some((k.to_string(), m)) } else { None }).collect();
            for (id, el) in els {
                let kind = match el.get(&txn, "props") {
                    Some(Out::YMap(p)) => match p.get(&txn, "kind") {
                        Some(Out::Any(Any::String(s))) => s.to_string(),
                        _ => String::new(),
                    },
                    _ => String::new(),
                };
                if matches!(el.get(&txn, "type"), Some(Out::Any(Any::String(t))) if &*t == "embed") {
                    if kind == "video" {
                        notes.external += 1;
                    } else {
                        notes.embeds += 1;
                        elements.remove(&mut txn, &id);
                        continue;
                    }
                }
                if let Some(Out::YXmlFragment(f)) = el.get(&txn, "text") {
                    let nodes: Vec<XmlOut> = f.children(&txn).collect();
                    for n in nodes {
                        walk(&mut txn, n, links, &mut notes, &mut text);
                    }
                }
            }
        }
    }
    let txn = doc.transact();
    // Fichiers cités par les valeurs (images, fonds, logo, vidéos envoyées), jamais par l'encodage brut.
    let mut uploads = BTreeSet::new();
    for m in [&meta, &slides, &layouts] {
        strings(&m.to_json(&txn), &mut |s| uploads.extend(crate::storage::upload_refs(s).into_iter().map(str::to_string)));
    }
    let state = txn.encode_state_as_update_v1(&StateVector::default());
    Some(Deck { state, text: text.split_whitespace().collect::<Vec<_>>().join(" "), uploads: uploads.into_iter().collect(), notes })
}

fn strings(v: &Any, f: &mut impl FnMut(&str)) {
    match v {
        Any::String(s) => f(s),
        Any::Array(a) => a.iter().for_each(|x| strings(x, f)),
        Any::Map(m) => m.values().for_each(|x| strings(x, f)),
        _ => {}
    }
}

fn walk(txn: &mut TransactionMut, node: XmlOut, links: &LinkMap, notes: &mut Notes, text: &mut String) {
    match node {
        XmlOut::Text(t) => {
            text.push(' ');
            text.push_str(&plain(txn, &t));
            unlink(txn, &t, links, notes);
        }
        XmlOut::Element(e) => {
            let c: Vec<XmlOut> = e.children(txn).collect();
            c.into_iter().for_each(|n| walk(txn, n, links, notes, text));
        }
        XmlOut::Fragment(e) => {
            let c: Vec<XmlOut> = e.children(txn).collect();
            c.into_iter().for_each(|n| walk(txn, n, links, notes, text));
        }
    }
}

fn plain<T: ReadTxn>(txn: &T, t: &XmlTextRef) -> String {
    (t.diff(txn, |_| ()) as Vec<Diff<()>>).into_iter().filter_map(|d| if let Out::Any(Any::String(s)) = d.insert { Some(s.to_string()) } else { None }).collect()
}

/// Un lien vers l'espace devient du texte.
fn unlink(txn: &mut TransactionMut, t: &XmlTextRef, links: &LinkMap, notes: &mut Notes) {
    let mut at = 0u32;
    let mut cut: Vec<(u32, u32, Arc<str>)> = Vec::new();
    for d in t.diff(txn, |_| ()) as Vec<Diff<()>> {
        let len = match &d.insert {
            Out::Any(Any::String(s)) => s.len() as u32,
            _ => 1,
        };
        for (k, v) in d.attributes.iter().flat_map(|a| a.iter()) {
            let href = match v {
                Any::Map(m) => m.get("href"),
                v => Some(v),
            };
            if let (true, Some(Any::String(h))) = (k.starts_with("link"), href) {
                if !links.keeps(h) {
                    cut.push((at, len, k.clone()));
                }
            }
        }
        at += len;
    }
    for (at, len, k) in cut {
        notes.links += 1;
        t.format(txn, at, len, HashMap::from([(k, Any::Null)]).into_iter().collect());
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use yrs::types::xml::{XmlElementPrelim, XmlTextPrelim};
    use yrs::{MapPrelim, TextPrelim, XmlFragmentPrelim};

    pub(in crate::portals) fn sample() -> Vec<u8> {
        let doc = Doc::with_client_id(7);
        let (slides, meta) = (doc.get_or_insert_map("slides"), doc.get_or_insert_map("meta"));
        let mut txn = doc.transact_mut();
        meta.insert(&mut txn, "masterLogoSrc", "/uploads/logo.png");
        let s = slides.insert(&mut txn, "s1", MapPrelim::default());
        s.insert(&mut txn, "background", "image:/uploads/fond.jpg");
        let n = s.insert(&mut txn, "notes", TextPrelim::new("ne pas dire que le sujet a fuité"));
        n.push(&mut txn, " du tout");
        let els = s.insert(&mut txn, "elements", MapPrelim::default());
        for (id, kind) in [("board", "tasks"), ("page", "page"), ("clip", "video")] {
            let e = els.insert(&mut txn, id, MapPrelim::default());
            e.insert(&mut txn, "type", "embed");
            let p = e.insert(&mut txn, "props", MapPrelim::default());
            p.insert(&mut txn, "kind", kind);
            p.insert(&mut txn, "title", format!("titre-{id}"));
        }
        let e = els.insert(&mut txn, "t", MapPrelim::default());
        e.insert(&mut txn, "type", "text");
        let f = e.insert(&mut txn, "text", XmlFragmentPrelim::default());
        let p = f.push_back(&mut txn, XmlElementPrelim::empty("paragraph"));
        let t = p.push_back(&mut txn, XmlTextPrelim::new("Théorème voir ici"));
        let link: HashMap<String, Any> = HashMap::from([("href".to_string(), Any::from("/w/00000000-0000-0000-0000-000000000009/doc/00000000-0000-0000-0000-000000000002"))]);
        // « voir » : après « Théorème » (10 octets).
        t.format(&mut txn, 11, 4, HashMap::from([(Arc::from("link"), Any::Map(Arc::new(link)))]).into_iter().collect());
        drop(txn);
        let txn = doc.transact();
        txn.encode_state_as_update_v1(&StateVector::default())
    }

    #[test]
    fn notes_workspace_items_and_links_leave_the_state() {
        let d = freeze(&sample(), &LinkMap::default()).unwrap();
        let raw = String::from_utf8_lossy(&d.state).into_owned();
        for gone in ["fuit", "du tout", "titre-board", "titre-page"] {
            assert!(!raw.contains(gone), "{gone}");
        }
        assert!(raw.contains("titre-clip") && raw.contains("Théorème"));
        assert_eq!((d.notes.embeds, d.notes.external, d.notes.links), (2, 1, 1));
        assert_eq!(d.uploads, vec!["fond.jpg", "logo.png"]);
        assert_eq!(d.text, "Théorème voir ici");
        // Relu : plus aucun lien vers l'espace.
        assert_eq!(freeze(&d.state, &LinkMap::default()).unwrap().notes.links, 0);
        assert!(freeze(b"\xff\xff", &LinkMap::default()).is_none());
    }
}
