//! Octets d'un portail sur le disque : `uploads/portals/<portail>/<empreinte>`, une seule fois par portail.
//! Tout ce qui écrit ou nettoie tient la ligne du portail verrouillée (`lock`).

use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use tokio::io::AsyncReadExt;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::upload::UPLOAD_DIR;

pub fn root() -> PathBuf {
    PathBuf::from(UPLOAD_DIR).join("portals")
}

pub fn dir(portal: Uuid) -> PathBuf {
    root().join(portal.to_string())
}

pub fn blob(portal: Uuid, hash: &str) -> PathBuf {
    dir(portal).join(hash)
}

fn io(e: std::io::Error) -> ApiError {
    ApiError::Internal(format!("portal files: {e}"))
}

/// Contenu à figer : un fichier de l'espace, ou des octets fabriqués à la publication.
#[derive(Clone, Debug)]
pub enum Origin {
    File(PathBuf),
    Bytes(std::sync::Arc<Vec<u8>>),
    /// Archive fabriquée au moment de publier : (chemin, contenu). Son empreinte est celle de la liste.
    Zip(Vec<(String, Source)>),
}

#[derive(Clone, Debug)]
pub enum Source {
    File(PathBuf),
    Text(String),
}

#[derive(Clone, Debug)]
pub struct Asset {
    pub name: String,
    pub mime: String,
    pub hash: String,
    pub size: i64,
    pub origin: Origin,
}

impl Asset {
    pub fn bytes(name: &str, mime: &str, data: Vec<u8>) -> Asset {
        Asset { name: name.into(), mime: mime.into(), hash: hex::encode(Sha256::digest(&data)), size: data.len() as i64, origin: Origin::Bytes(std::sync::Arc::new(data)) }
    }

    /// `None` : fichier absent du disque.
    pub async fn file(name: &str, mime: &str, path: PathBuf) -> Option<Asset> {
        let (hash, size) = hash_file(&path).await?;
        Some(Asset { name: name.into(), mime: mime.into(), hash, size, origin: Origin::File(path) })
    }
}

impl Asset {
    /// Archive zip de fichiers ; un fichier absent du disque en est écarté.
    pub async fn zip(name: &str, files: Vec<(String, Source)>) -> Asset {
        let mut h = Sha256::new();
        let (mut size, mut kept) = (0, Vec::new());
        for (path, src) in files {
            let (hash, n) = match &src {
                Source::File(p) => match hash_file(p).await {
                    Some(x) => x,
                    None => continue,
                },
                Source::Text(t) => (hex::encode(Sha256::digest(t.as_bytes())), t.len() as i64),
            };
            h.update(format!("{path}\0{hash}\0").as_bytes());
            size += n;
            kept.push((path, src));
        }
        Asset { name: name.into(), mime: "application/zip".into(), hash: format!("zip-{}", hex::encode(h.finalize())), size, origin: Origin::Zip(kept) }
    }
}

/// Écrit l'archive fichier par fichier, sans les garder tous en mémoire ; rend sa taille.
async fn write_zip(files: &[(String, Source)], dest: PathBuf) -> std::io::Result<i64> {
    let files = files.to_vec();
    tokio::task::spawn_blocking(move || {
        use std::io::Write;
        let mut w = zip::ZipWriter::new(std::fs::File::create(&dest)?);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (path, src) in files {
            w.start_file(path, opts).map_err(std::io::Error::other)?;
            match src {
                Source::File(p) => {
                    std::io::copy(&mut std::fs::File::open(p)?, &mut w)?;
                }
                Source::Text(t) => w.write_all(t.as_bytes())?,
            }
        }
        w.finish().map_err(std::io::Error::other)?.sync_all()?;
        Ok(std::fs::metadata(&dest)?.len() as i64)
    })
    .await
    .map_err(std::io::Error::other)?
}

type HashCache = dashmap::DashMap<PathBuf, (u64, Option<SystemTime>, String)>;

/// Empreinte et taille d'un fichier, gardées tant qu'il n'a pas changé (l'aperçu relit tout le portail).
pub async fn hash_file(path: &Path) -> Option<(String, i64)> {
    static CACHE: std::sync::OnceLock<HashCache> = std::sync::OnceLock::new();
    let cache = CACHE.get_or_init(HashCache::new);
    let meta = tokio::fs::metadata(path).await.ok().filter(|m| m.is_file())?;
    let modified = meta.modified().ok();
    if let Some(c) = cache.get(path) {
        if c.0 == meta.len() && c.1 == modified {
            return Some((c.2.clone(), c.0 as i64));
        }
    }
    let mut f = tokio::fs::File::open(path).await.ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 128 * 1024];
    loop {
        match f.read(&mut buf).await.ok()? {
            0 => break,
            n => h.update(&buf[..n]),
        }
    }
    let hash = hex::encode(h.finalize());
    if cache.len() > 20_000 {
        cache.clear();
    }
    cache.insert(path.to_path_buf(), (meta.len(), modified, hash.clone()));
    Some((hash, meta.len() as i64))
}

/// Verrouille le portail pour la durée de la transaction ; rend `withdraw_rev`.
pub async fn lock(tx: &mut PgConnection, portal: Uuid) -> ApiResult<i64> {
    sqlx::query_scalar("SELECT withdraw_rev FROM portals WHERE page_id = $1 FOR UPDATE").bind(portal).fetch_optional(tx).await?.ok_or(ApiError::NotFound)
}

/// Copie un contenu dans le portail (sans effet s'il y est déjà). Le contenu écrit est vérifié : un PDF recompilé
/// entre l'aperçu et la publication ne doit pas sortir sous l'empreinte de l'ancien.
pub async fn put(tx: &mut PgConnection, portal: Uuid, a: &Asset) -> ApiResult<()> {
    let known = sqlx::query("INSERT INTO portal_blobs (portal_id, hash, size) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING")
        .bind(portal)
        .bind(&a.hash)
        .bind(a.size)
        .execute(&mut *tx)
        .await?
        .rows_affected()
        == 0;
    let dest = blob(portal, &a.hash);
    if known && tokio::fs::try_exists(&dest).await.unwrap_or(false) {
        return Ok(());
    }
    tokio::fs::create_dir_all(dir(portal)).await.map_err(io)?;
    let tmp = dir(portal).join(format!(".tmp-{}", Uuid::new_v4()));
    match &a.origin {
        Origin::Bytes(b) => tokio::fs::write(&tmp, b.as_slice()).await.map_err(io)?,
        Origin::Zip(files) => {
            let size = write_zip(files, tmp.clone()).await.map_err(io)?;
            sqlx::query("UPDATE portal_blobs SET size = $3 WHERE portal_id = $1 AND hash = $2").bind(portal).bind(&a.hash).bind(size).execute(&mut *tx).await?;
        }
        Origin::File(p) => {
            tokio::fs::copy(p, &tmp).await.map_err(io)?;
            if hash_file(&tmp).await.map(|(h, _)| h).as_deref() != Some(a.hash.as_str()) {
                let _ = tokio::fs::remove_file(&tmp).await;
                return Err(ApiError::Conflict("portal_changed".into()));
            }
        }
    }
    tokio::fs::rename(&tmp, &dest).await.map_err(io)
}

pub struct Quota {
    pub used: i64,
    pub limit: i64,
}

/// Place prise par les portails de l'espace (fichiers et copies figées) et limite.
pub async fn quota(pool: &PgPool, ws: Uuid) -> ApiResult<Quota> {
    let (used, mb): (i64, i32) = sqlx::query_as(
        "SELECT COALESCE((SELECT SUM(b.size) FROM portal_blobs b JOIN pages_all p ON p.id = b.portal_id WHERE p.workspace_id = w.id), 0)::bigint, w.portal_quota_mb
         FROM workspaces w WHERE w.id = $1",
    )
    .bind(ws)
    .fetch_one(pool)
    .await?;
    Ok(Quota { used, limit: mb as i64 * 1024 * 1024 })
}

/// Empreintes déjà gardées par le portail (elles ne comptent pas une seconde fois).
pub async fn known(pool: &PgPool, portal: Uuid) -> ApiResult<HashSet<String>> {
    Ok(sqlx::query_scalar("SELECT hash FROM portal_blobs WHERE portal_id = $1").bind(portal).fetch_all(pool).await?.into_iter().collect())
}

/// Retire du portail les contenus et octets que plus rien ne cite.
pub async fn collect(pool: &PgPool, portal: Uuid) -> ApiResult<()> {
    let mut tx = pool.begin().await?;
    lock(&mut tx, portal).await?;
    sqlx::query("DELETE FROM portal_contents c WHERE c.portal_id = $1 AND NOT EXISTS (SELECT 1 FROM portal_items i WHERE i.portal_id = $1 AND i.content_hash = c.hash)")
        .bind(portal)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "DELETE FROM portal_blobs b WHERE b.portal_id = $1
           AND NOT EXISTS (SELECT 1 FROM portal_assets a WHERE a.portal_id = $1 AND a.blob_hash = b.hash)
           AND NOT EXISTS (SELECT 1 FROM portal_files f WHERE f.portal_id = $1 AND f.hash = b.hash)
           AND NOT EXISTS (SELECT 1 FROM portal_versions v WHERE v.portal_id = $1 AND v.site->'logo'->>'hash' = b.hash)",
    )
    .bind(portal)
    .execute(&mut *tx)
    .await?;
    let keep: HashSet<String> = sqlx::query_scalar("SELECT hash FROM portal_blobs WHERE portal_id = $1").bind(portal).fetch_all(&mut *tx).await?.into_iter().collect();
    if let Ok(mut d) = tokio::fs::read_dir(dir(portal)).await {
        while let Ok(Some(e)) = d.next_entry().await {
            let name = e.file_name().to_string_lossy().into_owned();
            // Un envoi en cours écrit dans `.tmp-…` sans tenir le verrou : laissé une journée.
            let fresh_tmp = name.starts_with(".tmp-") && e.metadata().await.ok().and_then(|m| m.modified().ok()).and_then(|m| m.elapsed().ok()).is_none_or(|d| d.as_secs() < 86_400);
            if !keep.contains(&name) && !fresh_tmp {
                let _ = tokio::fs::remove_file(e.path()).await;
            }
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Nettoyage : octets orphelins des portails, dossiers des portails supprimés. Renvoie le nombre de dossiers retirés.
pub async fn sweep(pool: &PgPool) -> ApiResult<usize> {
    let mut gone = 0;
    let Ok(mut d) = tokio::fs::read_dir(root()).await else { return Ok(0) };
    while let Ok(Some(e)) = d.next_entry().await {
        let Ok(id) = Uuid::parse_str(&e.file_name().to_string_lossy()) else { continue };
        let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM portals WHERE page_id = $1)").bind(id).fetch_one(pool).await?;
        if exists {
            match collect(pool, id).await {
                Ok(()) | Err(ApiError::NotFound) => {}
                Err(e) => return Err(e),
            }
        } else if tokio::fs::remove_dir_all(e.path()).await.is_ok() {
            gone += 1;
        }
    }
    Ok(gone)
}

pub fn start_sweep_loop(pool: PgPool) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
            if let Some(Ok(n)) = crate::bg::guard_result("portals", sweep(&pool)).await {
                if n > 0 {
                    tracing::info!("portals: {n} folder(s) of deleted portals removed");
                }
            }
        }
    });
}
