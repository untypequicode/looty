//! Lien entre les lignes des sources et leur place dans le PDF, pour l'aperçu synchronisé.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use typst::layout::{Frame, FrameItem, Point, Transform};
use typst::syntax::{FileId, Source, Span, VirtualRoot};
use typst::{World, WorldExt};
use typst_layout::PagedDocument;

const MAX: usize = 20_000;

/// Une ligne d'un fichier du projet et l'endroit où son texte commence (`y` en points, depuis le haut de la page).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Position {
    pub file: String,
    pub line: u32,
    pub page: u32,
    pub y: f32,
}

pub(crate) fn of(world: &dyn World, document: &PagedDocument) -> Vec<Position> {
    let mut walk = Walk { world, sources: HashMap::new(), last: Span::detached(), seen: HashMap::new(), out: Vec::new() };
    for (i, page) in document.pages().iter().enumerate() {
        walk.frame(&page.frame, Transform::identity(), i as u32 + 1);
    }
    walk.out
}

struct Walk<'a> {
    world: &'a dyn World,
    sources: HashMap<FileId, Option<Source>>,
    last: Span,
    /// Une ligne répétée (en-tête, sommaire) garde une position par page au plus.
    seen: HashMap<(FileId, usize), u32>,
    out: Vec<Position>,
}

impl Walk<'_> {
    fn frame(&mut self, frame: &Frame, at: Transform, page: u32) {
        for (pos, item) in frame.items() {
            match item {
                FrameItem::Group(g) => self.frame(&g.frame, at.pre_concat(Transform::translate(pos.x, pos.y)).pre_concat(g.transform), page),
                FrameItem::Text(t) => {
                    let top = pos.y - t.size;
                    for g in &t.glyphs {
                        self.push(g.span.0, Point::new(pos.x, top).transform(at), page);
                    }
                }
                FrameItem::Image(_, _, span) => self.push(*span, pos.transform(at), page),
                _ => {}
            }
        }
    }

    fn push(&mut self, span: Span, at: Point, page: u32) {
        // Les glyphes d'un même mot partagent leur `span`.
        if span == self.last || self.out.len() >= MAX {
            return;
        }
        self.last = span;
        let Some(id) = span.id().filter(|id| matches!(id.root(), VirtualRoot::Project)) else { return };
        let world = self.world;
        let Some(source) = self.sources.entry(id).or_insert_with(|| world.source(id).ok()) else { return };
        let Some(line) = world.range(span).and_then(|r| source.lines().byte_to_line(r.start)) else { return };
        if self.seen.insert((id, line), page) == Some(page) {
            return;
        }
        self.out.push(Position { file: id.vpath().get_without_slash().to_string(), line: line as u32 + 1, page, y: at.y.to_pt() as f32 });
    }
}
