//! Un dessin Excalidraw en SVG, pour l'envoyer en image à un client MCP (#621) : des notes manuscrites ne se
//! racontent pas. Tracé simplifié (traits nets, une seule police) : le rendu exact n'existe que dans le navigateur.

use serde_json::Value;
use std::fmt::Write;

const MARGIN: f64 = 20.0;

fn num(e: &Value, key: &str) -> f64 {
    e[key].as_f64().unwrap_or(0.0)
}

fn escape(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Couleur telle quelle si elle en a l'air : la scène vient de la page, rien d'autre ne doit entrer dans le SVG.
fn colour<'a>(e: &'a Value, key: &str, default: &'a str) -> &'a str {
    e[key].as_str().filter(|c| !c.is_empty() && c.len() < 40 && c.chars().all(|c| c.is_ascii_alphanumeric() || "#(),.% ".contains(c))).unwrap_or(default)
}

fn points(e: &Value) -> Vec<(f64, f64)> {
    let (x, y) = (num(e, "x"), num(e, "y"));
    e["points"].as_array().into_iter().flatten().filter_map(|p| Some((x + p[0].as_f64()?, y + p[1].as_f64()?))).collect()
}

/// Chemin passant par les points, en courbe (Catmull-Rom) si la ligne est arrondie.
fn path(p: &[(f64, f64)], round: bool) -> String {
    let mut d = String::new();
    for (i, (x, y)) in p.iter().enumerate() {
        if i == 0 {
            let _ = write!(d, "M{x:.2} {y:.2}");
        } else if round && p.len() > 2 {
            let (a, b, c, e) = (p[i.saturating_sub(2)], p[i - 1], p[i], p[(i + 1).min(p.len() - 1)]);
            let _ = write!(d, "C{:.2} {:.2} {:.2} {:.2} {x:.2} {y:.2}", b.0 + (c.0 - a.0) / 6.0, b.1 + (c.1 - a.1) / 6.0, c.0 - (e.0 - b.0) / 6.0, c.1 - (e.1 - b.1) / 6.0);
        } else {
            let _ = write!(d, "L{x:.2} {y:.2}");
        }
    }
    // Un point seul (un « . » tracé à la main) : un trait nul, que le bout arrondi rend visible.
    if let [(x, y)] = p {
        let _ = write!(d, "L{:.2} {y:.2}", x + 0.01);
    }
    d
}

/// Pointe de flèche en `tip`, venant de `from`.
fn head(from: (f64, f64), tip: (f64, f64), width: f64) -> String {
    let a = (tip.1 - from.1).atan2(tip.0 - from.0);
    let size = (8.0 + 4.0 * width).min((tip.0 - from.0).hypot(tip.1 - from.1) / 2.0);
    let side = |t: f64| (tip.0 - size * (a + t).cos(), tip.1 - size * (a + t).sin());
    let (l, r) = (side(0.4), side(-0.4));
    format!("M{:.2} {:.2}L{:.2} {:.2}L{:.2} {:.2}", l.0, l.1, tip.0, tip.1, r.0, r.1)
}

/// La scène en SVG ; `None` si elle est vide ou illisible.
pub(super) fn svg(scene: &str) -> Option<String> {
    let v: Value = serde_json::from_str(scene).ok()?;
    let (mut left, mut top, mut right, mut bottom) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut body = String::new();
    for e in v["elements"].as_array()?.iter().filter(|e| e["isDeleted"] != true) {
        let (x, y, w, h) = (num(e, "x"), num(e, "y"), num(e, "width"), num(e, "height"));
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        let width = e["strokeWidth"].as_f64().unwrap_or(2.0).clamp(0.1, 100.0);
        let stroke = colour(e, "strokeColor", "#1e1e1e");
        let fill = colour(e, "backgroundColor", "none");
        // Un fond hachuré est rendu en aplat léger : le texte posé dessus reste lisible.
        let fill_opacity = if e["fillStyle"] == "solid" { 1.0 } else { 0.4 };
        let dash = match e["strokeStyle"].as_str() {
            Some("dashed") => " stroke-dasharray=\"8 8\"",
            Some("dotted") => " stroke-dasharray=\"2 6\"",
            _ => "",
        };
        let round = !e["roundness"].is_null();
        let style = format!("stroke=\"{stroke}\" stroke-width=\"{width:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"");
        let filled = format!("{style}{dash} fill=\"{fill}\" fill-opacity=\"{fill_opacity}\"");
        let pts = points(e);
        let shape = match e["type"].as_str().unwrap_or("") {
            "rectangle" | "embeddable" | "iframe" => {
                let r = if round { (w.abs().min(h.abs()) / 4.0).min(32.0) } else { 0.0 };
                format!("<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" rx=\"{r:.2}\" {filled}/>")
            }
            "ellipse" => format!("<ellipse cx=\"{cx:.2}\" cy=\"{cy:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" {filled}/>", w / 2.0, h / 2.0),
            "diamond" => format!("<path d=\"M{cx:.2} {y:.2}L{:.2} {cy:.2}L{cx:.2} {:.2}L{x:.2} {cy:.2}Z\" {filled}/>", x + w, y + h),
            "line" if !pts.is_empty() => {
                // Une ligne fermée est une forme pleine ; ouverte, elle n'a pas de fond.
                let closed = pts.len() > 2 && pts[0] == pts[pts.len() - 1];
                format!("<path d=\"{}\" {}/>", path(&pts, round), if closed { filled } else { format!("{style}{dash} fill=\"none\"") })
            }
            "arrow" if !pts.is_empty() => {
                let mut s = format!("<path d=\"{}\" {style}{dash} fill=\"none\"/>", path(&pts, round));
                if pts.len() > 1 {
                    let n = pts.len();
                    for (tip, from, end) in [(pts[n - 1], pts[n - 2], "endArrowhead"), (pts[0], pts[1], "startArrowhead")] {
                        if !e[end].is_null() {
                            let _ = write!(s, "<path d=\"{}\" {style} fill=\"none\"/>", head(from, tip, width));
                        }
                    }
                }
                s
            }
            // À main levée : Excalidraw dessine un trait plus épais que sa valeur, qui varie avec la pression.
            "freedraw" if !pts.is_empty() => format!("<path d=\"{}\" stroke=\"{stroke}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\"/>", path(&pts, true), width * 2.0),
            "text" => {
                let size = e["fontSize"].as_f64().unwrap_or(20.0);
                let line = e["lineHeight"].as_f64().unwrap_or(1.25) * size;
                let (anchor, tx) = match e["textAlign"].as_str() {
                    Some("center") => ("middle", cx),
                    Some("right") => ("end", x + w),
                    _ => ("start", x),
                };
                // La police du serveur est plus large que celles d'Excalidraw : un peu plus petite, elle tient dans sa forme.
                let mut s = format!("<g font-family=\"DejaVu Sans, sans-serif\" font-size=\"{:.2}\" fill=\"{stroke}\" text-anchor=\"{anchor}\">", size * 0.85);
                for (i, l) in e["text"].as_str().unwrap_or("").lines().enumerate() {
                    let _ = write!(s, "<text x=\"{tx:.2}\" y=\"{:.2}\" xml:space=\"preserve\">{}</text>", y + line * i as f64 + (line + size * 0.6) / 2.0, escape(l));
                }
                s + "</g>"
            }
            // Une image collée est dans la scène ; toute autre adresse est laissée de côté.
            "image" => match e["fileId"].as_str().and_then(|id| v["files"][id]["dataURL"].as_str()).filter(|d| d.starts_with("data:image/")) {
                Some(d) => format!("<image x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" preserveAspectRatio=\"none\" href=\"{}\"/>", escape(d)),
                None => continue,
            },
            _ => continue,
        };
        let angle = num(e, "angle");
        let opacity = e["opacity"].as_f64().unwrap_or(100.0).clamp(0.0, 100.0) / 100.0;
        let _ = write!(body, "<g opacity=\"{opacity:.2}\" transform=\"rotate({:.2} {cx:.2} {cy:.2})\">{shape}</g>", angle.to_degrees());
        // Tourné : le cercle qui l'entoure, plus simple que ses coins.
        let corners = if angle != 0.0 {
            let r = w.hypot(h) / 2.0;
            vec![(cx - r, cy - r), (cx + r, cy + r)]
        } else if pts.is_empty() {
            vec![(x, y), (x + w, y + h)]
        } else {
            pts
        };
        for (a, b) in corners {
            (left, top, right, bottom) = (left.min(a), top.min(b), right.max(a), bottom.max(b));
        }
    }
    if body.is_empty() {
        return None;
    }
    let (w, h) = (right - left + 2.0 * MARGIN, bottom - top + 2.0 * MARGIN);
    Some(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.2}\" height=\"{h:.2}\" viewBox=\"{:.2} {:.2} {w:.2} {h:.2}\">{body}</svg>", left - MARGIN, top - MARGIN))
}

#[cfg(test)]
mod tests {
    use super::svg;
    use crate::mcp::reading::rendered;
    use resvg::tiny_skia::Pixmap;

    #[test]
    fn free_strokes_and_shapes_are_drawn_where_they_are() {
        // Un trait à main levée horizontal et un carré plein, loin de l'origine ; un trait effacé n'agrandit rien.
        let s = svg(r##"{"elements":[
            {"type":"freedraw","x":1000,"y":1000,"width":100,"height":0,"strokeColor":"#ff0000","strokeWidth":4,"points":[[0,0],[50,0],[100,0]]},
            {"type":"rectangle","x":1000,"y":1050,"width":50,"height":50,"strokeColor":"#0000ff","backgroundColor":"#0000ff","fillStyle":"solid"},
            {"type":"freedraw","x":-9000,"y":0,"points":[[0,0]],"isDeleted":true}]}"##).unwrap();
        let p = Pixmap::decode_png(&rendered(s.as_bytes()).unwrap()).unwrap();
        assert_eq!((p.width(), p.height()), (280, 280), "{s}");
        let at = |x: f64, y: f64| p.pixel(((x - 980.0) * 2.0) as u32, ((y - 980.0) * 2.0) as u32).map(|c| (c.red(), c.green(), c.blue())).unwrap();
        assert_eq!((at(1050.0, 1000.0), at(1025.0, 1075.0), at(1080.0, 1075.0)), ((255, 0, 0), (0, 0, 255), (255, 255, 255)));
    }

    #[test]
    fn every_kind_of_element_gives_a_drawing_that_opens() {
        let s = svg(r##"{"elements":[
            {"type":"ellipse","x":0,"y":0,"width":40,"height":40,"roundness":{"type":2},"strokeStyle":"dashed"},
            {"type":"diamond","x":60,"y":0,"width":40,"height":40,"angle":0.5,"opacity":50},
            {"type":"arrow","x":0,"y":60,"width":90,"height":20,"points":[[0,0],[40,20],[90,0]],"roundness":{"type":2},"endArrowhead":"arrow","startArrowhead":null},
            {"type":"line","x":0,"y":90,"points":[[0,0],[10,10],[0,20],[0,0]],"backgroundColor":"#ffc9c9"},
            {"type":"freedraw","x":5,"y":5,"points":[[0,0]]},
            {"type":"text","x":0,"y":120,"width":80,"height":50,"text":"a < b & \"c\"\n\u0001fin","fontSize":20,"textAlign":"center"},
            {"type":"selection","x":0,"y":0}]}"##).unwrap();
        assert!(s.contains("a &lt; b &amp; &quot;c&quot;") && s.contains(">fin<"), "{s}");
        rendered(s.as_bytes()).unwrap();
    }

    #[test]
    fn a_scene_cannot_bring_anything_else_into_the_svg() {
        let s = svg(r#"{"elements":[
            {"type":"rectangle","x":0,"y":0,"width":9,"height":9,"strokeColor":"\"/><image href=\"/etc/passwd\"/>"},
            {"type":"image","x":0,"y":0,"width":9,"height":9,"fileId":"f"}],"files":{"f":{"dataURL":"/etc/passwd"}}}"#).unwrap();
        assert!(!s.contains("<image") && !s.contains("passwd"), "{s}");
        for empty in ["{}", "oops", r#"{"elements":[]}"#, r#"{"elements":[{"type":"rectangle","isDeleted":true}]}"#] {
            assert!(svg(empty).is_none(), "{empty}");
        }
    }
}
