//! Lecture des pages par un client MCP (#621) : une page, plusieurs, leurs images, et la liste filtrée d'un espace.

use base64::Engine;
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use uuid::Uuid;

use super::tools::{within_reach, Call, Kind, IMAGE};
use crate::access::{require_member_or_guest, require_page_read, visible_pages, AuthUser, PageAccess};
use crate::ai_pages::{self, MAX_READ_CHARS};
use crate::ai_tools;
use crate::error::{ApiError, ApiResult};

/// Pages par réponse de `list_pages` : au-delà, le client ne lit pas la réponse entière.
const LIST: usize = 250;
pub(super) const MANY: usize = 20;
/// Une image part en base64 dans la réponse : au-delà, les clients la refusent.
const MAX_IMAGE: u64 = 4 * 1024 * 1024;
const MAX_MACROS: usize = 6000;
const MAX_SVG: usize = 60_000;
/// SVG rendu en PNG au plus.
pub(super) const MAX_SVG_FILE: u64 = 8 * 1024 * 1024;

fn number(c: &Call<'_>, arg: &str) -> ApiResult<Option<usize>> {
    match c.args.get(arg) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_u64().map(|n| Some(n as usize)).ok_or_else(|| ApiError::bad_request(format!("{arg} must be a positive integer"))),
    }
}

type Row = (Uuid, Option<Uuid>, String, bool, bool, String, DateTime<Utc>, i32);

pub(super) async fn list_pages(c: &Call<'_>) -> ApiResult<Value> {
    let ws = c.workspace()?;
    let role = require_member_or_guest(c.pool(), &c.client.user, ws).await?;
    let visible = visible_pages(c.pool(), &c.client.user, ws, role).await?;
    // Longueur lisible : sans les balises, mais avec la source des formules, qui est dans un attribut.
    let rows: Vec<Row> = sqlx::query_as(
        r#"SELECT id, parent_id, title, private_to IS NOT NULL, COALESCE(is_public, FALSE) AND share_token IS NOT NULL, default_view, updated_at,
                  length(btrim(regexp_replace(regexp_replace(COALESCE(content, ''), 'latex="([^"]*)"', '>\1<', 'g'), '<[^>]*>', '', 'g')))
           FROM pages WHERE workspace_id = $1 ORDER BY position, created_at"#,
    )
    .bind(ws)
    .fetch_all(c.pool())
    .await?;
    let own = c.client.sees_personal(ws);
    let seen = |id: &Uuid| visible.get(id).is_some_and(|a| *a != PageAccess::None);
    let rows: Vec<Row> = rows.into_iter().filter(|r| (own || !r.3) && seen(&r.0)).collect();
    // Profondeur sous la page demandée (1 : ses sous-pages directes), ou sous la racine de l'espace.
    let parents: HashMap<Uuid, Option<Uuid>> = rows.iter().map(|r| (r.0, r.1)).collect();
    let (under, max) = (c.id("parent_page_id"), number(c, "depth")?.unwrap_or(usize::MAX));
    let depth = |id: Uuid| -> Option<usize> {
        let mut at = id;
        for n in 1..=parents.len() + 1 {
            // Une page parente que la personne ne voit pas n'est pas citée : la page est alors à la racine.
            match parents.get(&at).copied().flatten().filter(|p| parents.contains_key(p)) {
                Some(p) if Some(p) == under => return Some(n),
                Some(p) => at = p,
                None => return under.is_none().then_some(n),
            }
        }
        None
    };
    let kept: Vec<&Row> = rows.iter().filter(|r| depth(r.0).is_some_and(|d| d <= max)).collect();
    let start = number(c, "start")?.unwrap_or(0);
    let pages: Vec<Value> = kept
        .iter()
        .skip(start)
        .take(LIST)
        .map(|(id, parent, title, personal, public, view, updated, size)| {
            let mut v = json!({ "page_id": id, "title": title, "characters": size, "updated_at": updated.to_rfc3339_opts(chrono::SecondsFormat::Secs, true), "person_can_edit": visible.get(id) == Some(&PageAccess::Write) });
            if let Some(p) = parent.filter(|p| parents.contains_key(p)) {
                v["parent_page_id"] = json!(p);
            }
            for (key, on) in [("personal", *personal), ("public", *public), ("presentation", view == "slides"), ("portal", view == "portal")] {
                if on {
                    v[key] = json!(true);
                }
            }
            v
        })
        .collect();
    let mut out = json!({ "total": kept.len(), "pages": pages });
    if start.saturating_add(LIST) < kept.len() {
        out["next_start"] = json!(start + LIST);
    }
    Ok(out)
}

/// Macros LaTeX de l'espace dont ce texte se sert : sans elles, `\ien` ne veut rien dire pour qui lit la source.
fn macros(preamble: &str, text: &str) -> Option<String> {
    let used = preamble.match_indices('\\').any(|(i, _)| {
        let before = preamble[..i].trim_end();
        let defined = ["\\def", "\\let", "\\newcommand", "\\newcommand{", "\\newcommand*{", "\\renewcommand", "\\renewcommand{", "\\renewcommand*{", "\\providecommand{", "\\DeclareMathOperator{", "\\DeclareMathOperator*{"].iter().any(|d| before.ends_with(d));
        let name: String = preamble[i + 1..].chars().take_while(char::is_ascii_alphabetic).collect();
        defined && !name.is_empty() && text.match_indices(&format!("\\{name}")).any(|(at, m)| !text[at + m.len()..].starts_with(|c: char| c.is_ascii_alphabetic()))
    });
    used.then(|| preamble.trim().chars().take(MAX_MACROS).collect())
}

/// Une page lue à partir de `start`, sur `budget` caractères au plus ; et le texte rendu.
async fn one(c: &Call<'_>, page: Uuid, start: usize, budget: usize) -> ApiResult<(Value, String)> {
    let (ws, _, access) = require_page_read(c.pool(), &c.client.user, page).await?;
    let (view, slides): (String, Option<String>) = sqlx::query_as("SELECT default_view, slides_markdown FROM pages WHERE id = $1").bind(page).fetch_one(c.pool()).await?;
    let (title, text, lost) = ai_tools::page_reading(c.pool(), page).await?;
    let md = if view == "slides" { slides.unwrap_or_default() } else { text };
    let part: String = md.chars().skip(start).take(budget).collect();
    let mut v = json!({
        "page_id": page, "workspace_id": ws, "title": title, "url": c.url(format!("/w/{ws}/doc/{page}")),
        "person_can_edit": access == PageAccess::Write, "markdown": part,
    });
    if view == "slides" {
        v["presentation"] = json!(true);
    } else {
        if !lost.is_empty() {
            v["not_shown"] = json!(lost);
        }
        let images = images_of(c, page).await?;
        if !images.is_empty() {
            v["images"] = json!(images.iter().enumerate().map(|(i, (src, alt))| {
                    let kind = mime_guess::from_path(src.split(['?', '#']).next().unwrap_or("")).first_or_octet_stream();
                    let mut x = json!({ "number": i + 1, "description": alt, "type": kind.essence_str() });
                    // Une image d'un autre site n'est pas chargée par Looty : inutile de la demander.
                    if !src.starts_with("/uploads/") {
                        x["outside_looty"] = json!(true);
                    }
                    x
                }).collect::<Vec<_>>());
        }
        let files = super::attachments::of(c, page).await?;
        if !files.is_empty() {
            v["attachments"] = json!(super::attachments::listed(&files).await);
        }
    }
    if start.saturating_add(budget) < md.chars().count() {
        v["next_start"] = json!(start + budget);
    }
    Ok((v, part))
}

async fn add_macros(c: &Call<'_>, ws: Uuid, text: &str, v: &mut Value) -> ApiResult<()> {
    let preamble: String = sqlx::query_scalar("SELECT latex_preamble FROM workspaces WHERE id = $1").bind(ws).fetch_one(c.pool()).await?;
    if let Some(m) = macros(&preamble, text) {
        v["latex_macros"] = json!(m);
    }
    Ok(())
}

pub(super) async fn read_page(c: &Call<'_>) -> ApiResult<Value> {
    let start = number(c, "start")?.unwrap_or(0);
    let (mut v, text) = one(c, c.need_id("page_id")?, start, MAX_READ_CHARS).await?;
    add_macros(c, c.workspace()?, &text, &mut v).await?;
    Ok(v)
}

/// Plusieurs pages d'un même espace, tant que la réponse tient ; celles qui n'y tiennent pas sont nommées.
pub(super) async fn read_pages(c: &Call<'_>) -> ApiResult<Value> {
    let (mut left, mut pages, mut later, mut all) = (MAX_READ_CHARS, Vec::new(), Vec::new(), String::new());
    for id in c.ids("page_ids") {
        if left == 0 {
            later.push(id);
            continue;
        }
        let (v, text) = one(c, id, 0, left).await?;
        left -= text.chars().count();
        all.push_str(&text);
        pages.push(v);
    }
    let mut v = json!({ "pages": pages });
    if !later.is_empty() {
        v["not_read"] = json!(later);
    }
    add_macros(c, c.workspace()?, &all, &mut v).await?;
    Ok(v)
}

async fn images_of(c: &Call<'_>, page: Uuid) -> ApiResult<Vec<(String, String)>> {
    let (state, html): (Option<Vec<u8>>, Option<String>) = sqlx::query_as("SELECT yjs_state, content FROM pages WHERE id = $1").bind(page).fetch_one(c.pool()).await?;
    let all = match state.filter(|s| !s.is_empty()) {
        Some(s) => ai_pages::images(&s).map_err(|e| ApiError::Internal(format!("yjs decode: {e}")))?,
        None => ai_pages::html_images(html.as_deref().unwrap_or("")),
    };
    Ok(all.into_iter().map(|(src, alt)| (local_upload(&c.state.base_url, &src).unwrap_or(src), alt)).collect())
}

/// Un fichier envoyé, cité par une page, doit être à la portée du jeton par lui-même : une page peut citer le
/// fichier d'un autre espace, ou d'une page personnelle, que ce client n'a pas le droit de lire.
pub(super) async fn upload_in_reach(c: &Call<'_>, page: Uuid, ws: Uuid, name: &str) -> ApiResult<()> {
    let from: Option<(Option<Uuid>, Option<Uuid>)> = sqlx::query_as("SELECT workspace_id, page_id FROM upload_files WHERE name = $1").bind(name).fetch_optional(c.pool()).await?;
    if let Some((space, holder)) = from {
        if space.is_some_and(|s| s != ws) {
            return Err(ApiError::NotFound);
        }
        if let Some(p) = holder.filter(|p| *p != page) {
            within_reach(c.pool(), c.client, Kind::Page, p).await?;
        }
    }
    // Droits de la personne, sans le passe-droit d'un administrateur de l'instance.
    let user = AuthUser { is_super_admin: false, ..c.client.user };
    if crate::file_access::decide(c.pool(), Some(&user), name, None, None).await? == crate::file_access::Decision::Denied {
        return Err(ApiError::NotFound);
    }
    Ok(())
}

/// Une image d'une page.
pub(super) async fn read_page_image(c: &Call<'_>) -> ApiResult<Value> {
    let (page, ws) = (c.need_id("page_id")?, c.workspace()?);
    require_page_read(c.pool(), &c.client.user, page).await?;
    let n = number(c, "number")?.unwrap_or(1);
    let images = images_of(c, page).await?;
    let (src, alt) = n.checked_sub(1).and_then(|i| images.get(i)).ok_or_else(|| ApiError::bad_request(format!("this page has {} image(s), numbered from 1", images.len())))?;
    let Some(name) = src.strip_prefix("/uploads/").map(|s| s.split(['?', '#']).next().unwrap_or(s)) else {
        return Err(ApiError::bad_request("this image is hosted outside Looty, which does not fetch it"));
    };
    upload_in_reach(c, page, ws, name).await?;
    let path = PathBuf::from(crate::upload::UPLOAD_DIR).join(name);
    let mut v = picture(&path, name, number(c, "start")?.unwrap_or(0), c.args.get("as_png").and_then(Value::as_bool).unwrap_or(false)).await?;
    v["page_id"] = json!(page);
    v["number"] = json!(n);
    v["description"] = json!(alt);
    Ok(v)
}

/// Type d'une image : par son nom, et sinon par ses premiers octets (un fichier de projet est rangé sans extension).
pub(super) fn image_type(name: &str, head: &[u8]) -> String {
    let by_name = mime_guess::from_path(name).first_or_octet_stream().essence_str().to_string();
    if by_name.starts_with("image/") {
        return by_name;
    }
    let text = String::from_utf8_lossy(&head[..head.len().min(1024)]).to_ascii_lowercase();
    match head {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xFF, 0xD8, 0xFF, ..] => "image/jpeg",
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        _ if text.trim_start().starts_with("<svg") || (text.trim_start().starts_with("<?xml") && text.contains("<svg")) => "image/svg+xml",
        _ => return by_name,
    }
    .to_string()
}

/// Une image PNG transparente posée sur un fond gris moyen ; `None` si elle ne se lit pas ou est trop grande.
fn on_grey(png: &[u8]) -> Option<Vec<u8>> {
    use resvg::tiny_skia::{Color, Pixmap, PixmapPaint, Transform};
    let image = Pixmap::decode_png(png).ok()?;
    if u64::from(image.width()) * u64::from(image.height()) > 25_000_000 {
        return None;
    }
    let mut out = Pixmap::new(image.width(), image.height())?;
    out.fill(Color::from_rgba8(128, 128, 128, 255));
    out.draw_pixmap(0, 0, image.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    out.encode_png().ok()
}

/// Les premiers octets d'un fichier, qui disent son type.
pub(super) async fn first_bytes(path: &std::path::Path) -> ApiResult<Vec<u8>> {
    use tokio::io::AsyncReadExt;
    let mut f = tokio::fs::File::open(path).await.map_err(|_| ApiError::NotFound)?;
    let mut buf = vec![0u8; 1024];
    let mut n = 0;
    while n < buf.len() {
        match f.read(&mut buf[n..]).await.map_err(|_| ApiError::NotFound)? {
            0 => break,
            k => n += k,
        }
    }
    buf.truncate(n);
    Ok(buf)
}

/// Rendu PNG d'un SVG, sur fond blanc, 2 000 pixels au plus de côté. Seules les images incluses (`data:`) sont
/// chargées : par défaut, usvg ouvrirait tout chemin du disque nommé dans le dessin, fichiers privés d'autres compris.
pub(super) fn rendered(svg: &[u8]) -> Result<Vec<u8>, String> {
    use resvg::{tiny_skia, usvg};
    static FONTS: std::sync::LazyLock<usvg::FontdbResolver> = std::sync::LazyLock::new(usvg::FontdbResolver::system);
    let resolvers = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver { resolve_data: usvg::ImageHrefResolver::default_data_resolver(), resolve_string: Box::new(|_, _, _| None) },
        font: &*FONTS,
    };
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default(), &resolvers).map_err(|e| e.to_string())?;
    let size = tree.size();
    let scale = (2000.0 / size.width().max(size.height())).min(2.0);
    let (w, h) = ((size.width() * scale).ceil().max(1.0) as u32, (size.height() * scale).ceil().max(1.0) as u32);
    let mut pixmap = tiny_skia::Pixmap::new(w, h).ok_or("empty drawing")?;
    pixmap.fill(tiny_skia::Color::WHITE);
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    pixmap.encode_png().map_err(|e| e.to_string())
}

/// Un SVG dessiné en PNG, avec ce qu'il faut en savoir.
pub(super) async fn drawn(svg: Vec<u8>, note: &str) -> ApiResult<Value> {
    let png = tokio::task::spawn_blocking(move || rendered(&svg)).await.map_err(|e| ApiError::Internal(e.to_string()))?.map_err(|e| ApiError::bad_request(format!("this drawing cannot be drawn: {e}")))?;
    Ok(json!({ "note": note, IMAGE: { "mime": "image/png", "data": base64::engine::general_purpose::STANDARD.encode(png) } }))
}

/// Adresse d'un fichier envoyé de cette instance, ramenée à `/uploads/…` : complète, ou sans `/` au début (pages
/// importées). `None` si le fichier est ailleurs.
pub(super) fn local_upload(base: &str, src: &str) -> Option<String> {
    let local = src.strip_prefix(base.trim_end_matches('/')).unwrap_or(src);
    let local = local.strip_prefix("./").or_else(|| local.strip_prefix('/')).unwrap_or(local);
    let name = local.strip_prefix("uploads/")?;
    Some(format!("/uploads/{}", crate::text::percent_decode(name.split(['?', '#']).next().unwrap_or(name))))
}

/// Une image sur le disque, telle qu'un client la lit : PNG, JPEG, GIF ou WebP en image, SVG en source, par
/// morceaux à partir de `start`, ou en PNG (`as_png`) : un dessin d'1 Mo ferait sinon 17 morceaux.
pub(super) async fn picture(path: &std::path::Path, name: &str, start: usize, as_png: bool) -> ApiResult<Value> {
    let mime = image_type(name, &first_bytes(path).await?);
    if mime == "image/svg+xml" && as_png {
        if tokio::fs::metadata(path).await.map_err(|_| ApiError::NotFound)?.len() > MAX_SVG_FILE {
            return Err(ApiError::bad_request("this drawing is over 8 MB, too large to draw here"));
        }
        let bytes = tokio::fs::read(path).await.map_err(|_| ApiError::NotFound)?;
        return drawn(bytes, "Drawn from the SVG on a white background. Text in a font this server lacks may be missing: read the source for it.").await;
    }
    if mime == "image/svg+xml" {
        let svg = tokio::fs::read_to_string(path).await.map_err(|_| ApiError::NotFound)?;
        let (svg, emptied) = drawing(&svg);
        let total = svg.chars().count();
        let mut v = json!({ "svg": svg.chars().skip(start).take(MAX_SVG).collect::<String>(), "total_chars": total });
        if start.saturating_add(MAX_SVG) < total {
            v["next_start"] = json!(start + MAX_SVG);
        }
        if emptied {
            v["note"] = json!("Embedded fonts and pictures were left out.");
        }
        return Ok(v);
    }
    if !matches!(mime.as_str(), "image/png" | "image/jpeg" | "image/gif" | "image/webp") {
        return Err(ApiError::bad_request(format!("an image of type {mime} cannot be sent here")));
    }
    if tokio::fs::metadata(path).await.map_err(|_| ApiError::NotFound)?.len() > MAX_IMAGE {
        return Err(ApiError::bad_request("this image is over 4 MB, too large to send here"));
    }
    let mut bytes = tokio::fs::read(path).await.map_err(|_| ApiError::NotFound)?;
    let mut v = json!({});
    if mime == "image/png" && transparent(&bytes) {
        // Un graphe exporté en mode sombre : sommets noirs, arêtes blanches. Sur fond blanc les unes disparaissent,
        // sur fond noir les autres ; sur gris moyen, tout se voit.
        let raw = bytes.clone();
        match tokio::task::spawn_blocking(move || on_grey(&raw)).await.ok().flatten() {
            Some(flat) => {
                bytes = flat;
                v["note"] = json!("The original has a transparent background: it is shown on mid grey, so that both dark and light lines show.");
            }
            None => v["note"] = json!("Transparent background: lines can look missing depending on the background they are shown on."),
        }
    }
    v[IMAGE] = json!({ "mime": mime, "data": base64::engine::general_purpose::STANDARD.encode(bytes) });
    Ok(v)
}

/// Une image PNG avec un canal de transparence, ou une couleur transparente (`tRNS`) : un dessin au trait exporté
/// sur fond transparent, souvent montré sur fond noir au modèle, où ses traits noirs disparaissent.
fn transparent(png: &[u8]) -> bool {
    if png.len() < 33 || &png[..8] != b"\x89PNG\r\n\x1a\n" {
        return false;
    }
    if matches!(png[25], 4 | 6) {
        return true;
    }
    let mut at = 8;
    while at + 8 <= png.len() {
        let len = u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]) as usize;
        match &png[at + 4..at + 8] {
            b"tRNS" => return true,
            b"IDAT" | b"IEND" => return false,
            _ => at = at.saturating_add(12).saturating_add(len),
        }
    }
    false
}

/// Source d'un SVG, que le modèle lit comme du texte : exacte, et rien n'est chargé ni exécuté. Les polices et images
/// embarquées (`data:`), énormes et illisibles, sont remplacées par un repère.
fn drawing(svg: &str) -> (String, bool) {
    let (mut out, mut rest, mut cut) = (String::new(), svg, false);
    while let Some(i) = rest.find("data:") {
        out.push_str(&rest[..i]);
        let end = rest[i..].find(['"', '\'', ')', '<']).map_or(rest.len(), |e| i + e);
        if end - i > 200 {
            out.push_str("data:(left out)");
            cut = true;
        } else {
            out.push_str(&rest[i..end]);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    (out, cut)
}

#[cfg(test)]
mod tests {
    use super::{drawing, image_type, macros, rendered, transparent};

    #[test]
    fn a_transparent_png_with_dark_and_light_lines_shows_both_on_grey() {
        use resvg::tiny_skia::{Color, Pixmap};
        let mut p = Pixmap::new(2, 1).unwrap();
        p.pixels_mut()[0] = Color::from_rgba8(18, 18, 18, 255).premultiply().to_color_u8();
        p.pixels_mut()[1] = Color::from_rgba8(255, 255, 255, 255).premultiply().to_color_u8();
        let flat = Pixmap::decode_png(&super::on_grey(&p.encode_png().unwrap()).unwrap()).unwrap();
        // Rien n'est plus transparent ; le noir et le blanc restent, le fond (ici absent) serait gris.
        assert!(flat.pixels().iter().all(|c| c.alpha() == 255));
        assert_eq!((flat.pixels()[0].red(), flat.pixels()[1].red()), (18, 255));
        assert!(super::on_grey(b"not a png").is_none());
    }

    #[test]
    fn an_image_without_extension_is_known_by_its_first_bytes() {
        assert_eq!(image_type("blob", b"\x89PNG\r\n\x1a\nrest"), "image/png");
        assert_eq!(image_type("blob", b"\xFF\xD8\xFF\xE0"), "image/jpeg");
        assert_eq!(image_type("x", b"  <?xml version=\"1.0\"?><svg xmlns=\"http://www.w3.org/2000/svg\"/>"), "image/svg+xml");
        assert_eq!(image_type("a.png", b"anything"), "image/png");
        assert_eq!(image_type("blob", b"%PDF-1.4"), "application/octet-stream");
    }

    #[test]
    fn a_drawing_is_drawn_on_white_without_fetching_anything() {
        let png = rendered(br#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><line x1="0" y1="10" x2="40" y2="10" stroke="black" stroke-width="4"/></svg>"#).unwrap();
        assert_eq!(&png[..4], b"\x89PNG");
        assert!(rendered(b"not svg").is_err());
        // Un fichier du disque nommé dans le dessin n'est jamais lu : le rendu reste le même, blanc.
        let dir = std::env::temp_dir().join(format!("svg-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let secret = dir.join("secret.png");
        std::fs::write(&secret, rendered(br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="red"/></svg>"#).unwrap()).unwrap();
        let empty = rendered(br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"></svg>"#).unwrap();
        for href in [secret.display().to_string(), "file://".to_string() + &secret.display().to_string(), "http://127.0.0.1:1/x.png".into()] {
            let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="10" height="10"><image xlink:href="{href}" href="{href}" width="10" height="10"/></svg>"#);
            assert_eq!(rendered(svg.as_bytes()).unwrap(), empty, "{href}");
        }
        // Sans cette précaution, usvg l'aurait lu.
        use resvg::{tiny_skia, usvg};
        let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><image href="{}" width="10" height="10"/></svg>"#, secret.display());
        let tree = usvg::Tree::from_data(svg.as_bytes(), &usvg::Options::default(), &usvg::Resolvers::default()).unwrap();
        let mut pixmap = tiny_skia::Pixmap::new(10, 10).unwrap();
        resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
        assert_eq!(pixmap.pixel(5, 5).map(|p| p.red()), Some(255), "the check above means nothing");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_transparent_png_is_noticed() {
        let png = |color: u8, chunk: &[u8; 4]| [b"\x89PNG\r\n\x1a\n".as_slice(), &[0, 0, 0, 13], b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, color, 0, 0, 0], &[0; 4], &[0, 0, 0, 0], chunk, &[0; 4]].concat();
        assert!(transparent(&png(6, b"IDAT")) && transparent(&png(2, b"tRNS")) && !transparent(&png(2, b"IDAT")) && !transparent(b"GIF89a"));
    }

    #[test]
    fn a_drawing_is_read_without_its_fonts_and_pictures() {
        let font = "A".repeat(5000);
        let (s, cut) = drawing(&format!("<svg><style>@font-face {{ src: url(data:font/woff2;base64,{font}) }}</style><image href=\"data:image/png;base64,{font}\"/><text>Noyau é</text></svg>"));
        assert!(cut && s.len() < 250 && s.contains("<text>Noyau é</text>") && s.contains("url(data:(left out))"), "{s}");
        assert_eq!(drawing("<svg><text>a</text></svg>"), ("<svg><text>a</text></svg>".into(), false));

    }

    #[test]
    fn macros_come_only_with_a_text_that_uses_them() {
        let p = "\\newcommand{\\ien}{[\\![1, n]\\!]}\n\\def\\al{\\alpha}\n\\DeclareMathOperator{\\Ker}{Ker}";
        assert_eq!(macros(p, "Soit $i \\in \\ien$").as_deref(), Some(p));
        assert!(macros(p, "$\\al$").is_some() && macros(p, "$\\Ker f$").is_some());
        // `\alpha` n'est pas `\al`, et n'est pas défini ici.
        assert_eq!(macros(p, "$\\alpha + \\ienne$"), None);
        assert_eq!(macros("", "$x$"), None);
    }
}
