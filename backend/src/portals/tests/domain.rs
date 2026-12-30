//! Nom de domaine d'un portail : qui l'attribue, et ce qui répond (ou non) quand on arrive par lui.

use super::*;

const DOMAIN: &str = "cours.example.org";

impl World {
    async fn assign(&self, who: Uuid, portal: Uuid, domain: Value) -> Res {
        self.call(Some(who), "PUT", &format!("/api/admin/portals/{portal}/domain"), Some(json!({ "domain": domain }))).await
    }

    /// Requête arrivée par ce nom d'hôte, comme la transmet un proxy inverse.
    async fn at(&self, host: &str, who: Option<Uuid>, method: &str, path: &str, body: Option<Value>) -> Res {
        let req = Request::builder().method(method).uri(path).header("host", host).header("content-type", "application/json");
        self.send(who, req, body.map_or(Body::empty(), |b| Body::from(b.to_string()))).await
    }

    async fn online(&self) -> &World {
        self.page("Accueil", "<p>bonjour</p>", Some(self.portal)).await;
        self.publish(self.ana).await;
        assert_eq!(self.assign(self.root, self.portal, json!(DOMAIN)).await.status, 200);
        self
    }
}

#[sqlx::test]
async fn only_an_instance_administrator_gives_a_domain(pool: PgPool) {
    let w = World::new(pool).await;
    for who in [w.ana, w.ben, w.vic, w.gus] {
        assert_eq!(w.assign(who, w.portal, json!(DOMAIN)).await.status, 403);
        assert_eq!(w.call(Some(who), "GET", "/api/admin/portals/domains", None).await.status, 403);
        assert_eq!(w.call(Some(who), "DELETE", &format!("/api/admin/portals/domains/{DOMAIN}"), None).await.status, 403);
    }
    assert_eq!(w.call(None, "PUT", &format!("/api/admin/portals/{}/domain", w.portal), Some(json!({ "domain": DOMAIN }))).await.status, 401);
    let r = w.assign(w.root, w.portal, json!(" https://Cours.Example.org/ ")).await;
    assert_eq!((r.status, r.body["domain"].clone()), (200, json!(DOMAIN)), "{}", r.body);
    for bad in ["localhost", "10.0.0.1", "cours.example.org/x", "cours.example.org:81", "a b.fr"] {
        assert_eq!(w.assign(w.root, w.portal, json!(bad)).await.body["error"], "portal_domain_invalid", "{bad}");
    }
    assert_eq!(w.assign(w.root, Uuid::new_v4(), json!("autre.example.org")).await.status, 404);
    // Un domaine, un portail.
    let other = w.call(Some(w.ana), "POST", &format!("/api/workspaces/{}/pages", w.ws), Some(json!({ "title": "Autre", "default_view": "portal" }))).await;
    let other: Uuid = other.body["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(w.assign(w.root, other, json!(DOMAIN)).await.body["error"], "portal_domain_taken");
    // Les personnes qui voient le portail voient son domaine ; seul l'administrateur peut le changer.
    let seen = w.call(Some(w.ana), "GET", &w.url(""), None).await.body;
    assert_eq!((seen["domain"]["name"].clone(), seen["domain"]["url"].clone(), seen["can_set_domain"].clone()), (json!(DOMAIN), json!("http://cours.example.org"), json!(false)));
    // Une copie du portail n'a pas de domaine.
    let copy = w.call(Some(w.ana), "POST", &w.url("/duplicate"), Some(json!({ "title": "Copie" }))).await;
    let copy = w.call(Some(w.ana), "GET", &format!("/api/workspaces/{}/portals/{}", w.ws, copy.body["id"].as_str().unwrap()), None).await.body;
    assert_eq!(copy["domain"], Value::Null);
}

#[sqlx::test]
async fn the_address_of_the_instance_is_never_a_portal(pool: PgPool) {
    let mut w = World::new(pool.clone()).await;
    w.app = crate::app(crate::state::AppState::new(pool, "https://looty.example.org".into()));
    for own in ["looty.example.org", "LOOTY.example.org.", "https://looty.example.org/"] {
        assert_eq!(w.assign(w.root, w.portal, json!(own)).await.body["error"], "portal_domain_instance", "{own}");
    }
    // Ni une autre adresse par laquelle l'administrateur utilise Looty en ce moment.
    let r = w.at("looty.lan", Some(w.root), "PUT", &format!("/api/admin/portals/{}/domain", w.portal), Some(json!({ "domain": "looty.lan" }))).await;
    assert_eq!(r.body["error"], "portal_domain_instance");
    // Même inscrite en base (BASE_URL changée après coup), elle reste celle de l'instance.
    sqlx::query("INSERT INTO portal_domains (domain, portal_id) VALUES ('looty.example.org', $1)").bind(w.portal).execute(&w.pool).await.unwrap();
    assert_eq!(w.at("looty.example.org", None, "GET", "/api/settings", None).await.status, 200);
    assert_eq!(w.at("backend:8080", None, "GET", "/api/portal-host?host=looty.example.org", None).await.body["portal"], false);
    assert_eq!(w.at("looty.example.org", Some(w.root), "GET", "/api/auth/me", None).await.body["authenticated"], true);
}

#[sqlx::test]
async fn on_the_domain_nothing_but_the_portal_answers(pool: PgPool) {
    let w = World::new(pool).await;
    w.online().await;
    let code = w.code().await;
    let site = w.at(DOMAIN, None, "GET", "/api/portals/domain", None).await;
    assert_eq!((site.status, site.body["title"].clone(), site.body["path"].clone()), (200, json!("L2 Info"), json!("/")));

    let ws = w.ws;
    let closed = [
        // Connexion et comptes
        ("GET", "/api/auth/me".to_string()), ("GET", "/api/auth/providers".into()), ("GET", "/api/auth/login".into()), ("POST", "/api/auth/local/login".into()), ("POST", "/api/auth/logout".into()), ("GET", "/api/setup".into()),
        // API, administration
        ("GET", "/api/workspaces".into()), ("GET", format!("/api/workspaces/{ws}/pages")), ("GET", w.url("")), ("POST", w.url("/cut")), ("GET", "/api/admin/settings".into()), ("GET", "/api/admin/portals/domains".into()), ("GET", "/api/openapi.json".into()), ("GET", "/api/settings".into()), ("GET", "/api/health".into()), ("GET", "/metrics".into()), ("GET", "/api/metrics".into()),
        // MCP, webhooks, temps réel
        ("POST", "/api/mcp".into()), ("GET", "/api/mcp".into()), ("POST", "/api/hooks/abc".into()), ("POST", "/api/github/webhook".into()), ("GET", "/api/ws".into()), ("GET", format!("/api/pages/{}/access", w.portal)),
        // Fichiers, liens publics, agendas
        ("GET", "/uploads/x.png".into()), ("GET", "/pages/x/".into()), ("GET", "/api/public/pages/x".into()), ("GET", "/api/ics/x.ics".into()), ("PROPFIND", "/dav/".into()), ("GET", "/.well-known/caldav".into()),
        // Les portails par leur code, celui-ci compris, et ce qui y ressemble
        ("GET", format!("/api/portals/{code}")), ("GET", "/api/portals/domainx".into()), ("GET", "/api/portals/domain%2e".into()), ("GET", "/api/portal-host?host=x.fr".into()), ("GET", "/".into()), ("OPTIONS", "/api/workspaces".into()),
    ];
    for host in [DOMAIN, "Cours.Example.org.:443"] {
        for (method, path) in &closed {
            for who in [None, Some(w.root)] {
                let r = w.at(host, who, method, path, Some(json!({}))).await;
                assert_eq!((r.status, r.body["error"].clone()), (404, json!("not_found")), "{host} {method} {path}");
                assert!(!r.headers.contains_key("set-cookie"));
            }
        }
    }
    // Rien n'a été fait par la demande de coupure.
    assert_eq!(w.visit(None, "").await.status, 200);
    // Témoin : ailleurs, ces mêmes adresses répondent.
    assert_eq!(w.at("looty.example.org", Some(w.root), "GET", "/api/workspaces", None).await.status, 200);
    assert_eq!(w.at("looty.example.org", None, "GET", "/api/health", None).await.status, 200);
    // Le nom transmis par un proxy compte autant que l'hôte, et en annoncer un autre n'ouvre rien.
    for (host, forwarded) in [("backend:8080", DOMAIN), (DOMAIN, "localhost"), (DOMAIN, "looty.example.org"), ("localhost", "looty.example.org, cours.example.org")] {
        let req = Request::builder().uri("/api/workspaces").header("host", host).header("x-forwarded-host", forwarded);
        assert_eq!(w.send(Some(w.root), req, Body::empty()).await.status, 404, "{host} {forwarded}");
    }
    // Un jeton n'y vaut pas plus qu'une session.
    let req = Request::builder().uri("/api/workspaces").header("host", DOMAIN).header("authorization", "Bearer looty_x");
    assert_eq!(w.send(None, req, Body::empty()).await.status, 404);
    // « domain » ne désigne rien ailleurs que sur un domaine.
    assert_eq!(w.call(None, "GET", "/api/portals/domain", None).await.status, 404);
}

#[sqlx::test]
async fn links_files_and_search_stay_on_the_domain_and_never_tell_the_code(pool: PgPool) {
    let w = World::new(pool).await;
    let img = upload("png", b"IMG").await;
    let doc = w.page("Cours 1", &format!(r#"<p>dérivée</p><img src="/uploads/{img}">"#), None).await;
    let from = w.page("Plan", &format!(r#"<p><a href="/w/{}/doc/{doc}">voir</a></p>"#, w.ws), None).await;
    let (site, _) = w.project("Démo", "site", &[("index.html", "<p>démo</p>")]).await;
    for id in [doc, from, site] {
        assert_eq!(w.link(w.ana, json!({ "kind": "page", "target_id": id })).await.status, 201);
    }
    w.online().await;
    let code = w.code().await;
    let get = async |path: &str| {
        let r = w.at(DOMAIN, None, "GET", path, None).await;
        assert!(!String::from_utf8_lossy(&r.raw).contains(&code), "{path} tells the secret code");
        r
    };
    let nav = get("/api/portals/domain").await.body["nav"].as_array().unwrap().clone();
    let key = |t: &str| find(&nav, t).unwrap();
    assert_eq!(flat(&nav).iter().find(|e| e["title"] == "Cours 1").unwrap()["path"], format!("/cours-1-{}", key("Cours 1")));
    let html = get(&format!("/api/portals/domain/items/{}", key("Plan"))).await.body["html"].as_str().unwrap().to_string();
    assert!(html.contains(&format!("href=\"/cours-1-{}\"", key("Cours 1"))), "{html}");
    let item = get(&format!("/api/portals/domain/items/{}", key("Cours 1"))).await.body;
    let file = format!("/api/portals/domain/items/{}/files/u/{img}", key("Cours 1"));
    assert!(item["html"].as_str().unwrap().contains(&file), "{item}");
    assert_eq!(get(&file).await.raw, b"IMG");
    assert_eq!(get("/api/portals/domain/search?q=derivee").await.body[0]["path"], format!("/cours-1-{}", key("Cours 1")));
    // Site HTML : isolé, avec un laissez-passer qui ne vaut que pour ce portail.
    let framed = get(&format!("/api/portals/domain/items/{}", key("Démo"))).await.body["site"].as_str().unwrap().to_string();
    let page = get(&framed).await;
    assert_eq!((page.status, page.headers["content-security-policy"].to_str().unwrap().starts_with("sandbox ")), (200, true));

    // Deuxième portail, avec son domaine : le laissez-passer du premier n'y ouvre rien, ni l'inverse.
    let other = w.call(Some(w.ana), "POST", &w.url("/duplicate"), Some(json!({ "title": "Autre" }))).await.body["id"].as_str().unwrap().parse::<Uuid>().unwrap();
    let path = format!("/api/workspaces/{}/portals/{other}", w.ws);
    let p = w.call(Some(w.ana), "POST", &format!("{path}/preview"), Some(json!({}))).await.body;
    assert_eq!(w.call(Some(w.ana), "POST", &format!("{path}/publish"), Some(json!({ "digest": p["digest"] }))).await.status, 200);
    assert_eq!(w.assign(w.root, other, json!("autre.example.org")).await.status, 200);
    let theirs = w.at("autre.example.org", None, "GET", "/api/portals/domain", None).await.body;
    assert_eq!(theirs["title"], "Autre");
    let demo = find(theirs["nav"].as_array().unwrap(), "Démo").unwrap();
    assert_eq!(w.at("autre.example.org", None, "GET", &framed.replace(&key("Démo"), &demo), None).await.status, 404);
    // À l'adresse habituelle, rien n'a changé.
    let usual = w.visit(None, "").await.body;
    assert_eq!(usual["path"], format!("/p/l2-info-{code}"));
}

#[sqlx::test]
async fn a_password_opens_the_domain_and_accounts_go_to_the_usual_address(pool: PgPool) {
    let w = World::new(pool).await;
    w.online().await;
    let word = Uuid::new_v4().to_string();
    assert_eq!(w.access(w.ana, json!({ "mode": "password", "password": word })).await.status, 204);
    // La session n'est pas lue ici : même un membre donne le mot de passe.
    for who in [None, Some(w.ana), Some(w.root)] {
        let r = w.at(DOMAIN, who, "GET", "/api/portals/domain", None).await;
        assert_eq!((r.status, r.body["error"].clone(), r.body.get("address").is_none()), (401, json!("portal_password"), true));
    }
    assert_eq!(w.at(DOMAIN, None, "POST", "/api/portals/domain/unlock", Some(json!({ "password": "faux" }))).await.body["error"], "portal_wrong_password");
    let ok = w.at(DOMAIN, None, "POST", "/api/portals/domain/unlock", Some(json!({ "password": word }))).await;
    assert_eq!(ok.status, 204);
    let set = ok.headers["set-cookie"].to_str().unwrap().to_string();
    assert!(set.contains("Path=/api/portals/domain;") && !set.to_lowercase().contains("domain=") && set.contains("HttpOnly") && set.contains("SameSite=Lax"), "{set}");
    assert!(!set.contains(&w.code().await));
    let cookie = set.split(';').next().unwrap();
    // Le cookie du visiteur passe, à côté d'autres qui sont ignorés.
    let open = Request::builder().uri("/api/portals/domain").header("host", DOMAIN).header("cookie", format!("looty_session=x; {cookie}; autre=1"));
    assert_eq!(w.send(None, open, Body::empty()).await.status, 200);

    assert_eq!(w.access(w.ana, json!({ "mode": "accounts", "scope": "instance" })).await.status, 204);
    for who in [None, Some(w.ana)] {
        let r = w.at(DOMAIN, who, "GET", "/api/portals/domain", None).await;
        assert_eq!((r.status, r.body["error"].clone()), (401, json!("portal_sign_in")));
        assert_eq!(r.body["address"], format!("http://localhost/p/{}", w.code().await));
        assert!(!r.body.to_string().contains("L2 Info"));
    }
    assert_eq!(w.visit(Some(w.gus), "").await.status, 200);
}

#[sqlx::test]
async fn a_domain_without_an_open_portal_shows_nothing_at_all(pool: PgPool) {
    let w = World::new(pool).await;
    // Pas encore publié.
    assert_eq!(w.assign(w.root, w.portal, json!(DOMAIN)).await.status, 200);
    let status = async || w.at(DOMAIN, None, "GET", "/api/portals/domain", None).await.status;
    assert_eq!(status().await, 404);
    assert_eq!(w.at(DOMAIN, Some(w.ana), "GET", "/api/portals/domain", None).await.status, 404, "not even to a member");
    w.page("Accueil", "<p>x</p>", Some(w.portal)).await;
    w.publish(w.ana).await;
    assert_eq!(status().await, 200);
    // Terminé, coupé, à la corbeille.
    sqlx::query("UPDATE portals SET closes_at = NOW() - interval '1 minute'").execute(&w.pool).await.unwrap();
    assert_eq!(status().await, 404);
    sqlx::query("UPDATE portals SET closes_at = NULL").execute(&w.pool).await.unwrap();
    w.call(Some(w.ana), "POST", &w.url("/cut"), None).await;
    assert_eq!(status().await, 404);
    w.call(Some(w.ana), "POST", &w.url("/resume"), None).await;
    // Une nouvelle adresse secrète ne change pas le domaine.
    w.call(Some(w.ana), "POST", &w.url("/address"), None).await;
    assert_eq!(status().await, 200);
    let settings = async || w.at(DOMAIN, Some(w.root), "GET", "/api/settings", None).await.status;
    // Retiré, ou portail supprimé : tant que le DNS mène ici, le domaine reste fermé.
    assert_eq!(w.assign(w.root, w.portal, Value::Null).await.status, 200);
    assert_eq!((status().await, settings().await), (404, 404));
    assert_eq!(w.assign(w.root, w.portal, json!(DOMAIN)).await.status, 200);
    assert_eq!(w.call(Some(w.root), "DELETE", &format!("/api/admin/portals/domains/{DOMAIN}"), None).await.status, 404, "in use");
    sqlx::query("DELETE FROM pages_all WHERE id = $1").bind(w.portal).execute(&w.pool).await.unwrap();
    assert_eq!((status().await, settings().await), (404, 404));
    let known = w.call(Some(w.root), "GET", "/api/admin/portals/domains", None).await.body;
    assert_eq!((known[0]["domain"].clone(), known[0]["portal"].clone()), (json!(DOMAIN), Value::Null));
    // Oublié par l'administrateur : il redevient une adresse comme une autre.
    assert_eq!(w.call(Some(w.root), "DELETE", &format!("/api/admin/portals/domains/{DOMAIN}"), None).await.status, 204);
    assert_eq!(settings().await, 200);
}

#[sqlx::test]
async fn a_domain_is_indexed_only_when_the_portal_asks_for_it(pool: PgPool) {
    let w = World::new(pool).await;
    let host = async |h: &str| w.call(None, "GET", &format!("/api/portal-host?host={h}"), None).await.body;
    assert_eq!(host(DOMAIN).await, json!({ "portal": false, "indexed": false }));
    w.online().await;
    assert_eq!(host("Cours.Example.org:443").await, json!({ "portal": true, "indexed": false }));
    assert_eq!(w.visit(None, "").await.body["canonical"], Value::Null);
    assert_eq!(w.call(Some(w.ana), "PUT", &w.url("/options"), Some(json!({ "indexed": true }))).await.status, 204);
    assert_eq!(host(DOMAIN).await["indexed"], true);
    // Aux deux adresses, la même adresse de référence.
    assert_eq!(w.visit(None, "").await.body["canonical"], "http://cours.example.org");
    assert_eq!(w.at(DOMAIN, None, "GET", "/api/portals/domain", None).await.body["canonical"], "http://cours.example.org");
    w.call(Some(w.ana), "POST", &w.url("/cut"), None).await;
    assert_eq!(host(DOMAIN).await, json!({ "portal": true, "indexed": false }));
}

#[sqlx::test]
async fn the_usual_address_leads_visitors_to_a_domain_that_works(pool: PgPool) {
    let w = World::new(pool).await;
    w.online().await;
    let to = async |who| w.visit(who, "").await.body["redirect"].clone();
    let yes = json!("http://cours.example.org");
    // Le domaine n'a encore rien reçu : y mener pourrait couper le portail.
    assert_eq!(to(None).await, Value::Null);
    assert_eq!(w.call(Some(w.ana), "GET", &w.url(""), None).await.body["domain"]["live"], false);
    let own = w.at(DOMAIN, None, "GET", "/api/portals/domain", None).await.body;
    assert_eq!(own["redirect"], Value::Null, "the domain itself never leads elsewhere");
    let seen = w.call(Some(w.ana), "GET", &w.url(""), None).await.body["domain"].clone();
    assert_eq!((seen["live"].clone(), seen["redirect"].clone()), (json!(true), json!(true)));
    // Les visiteurs, même avec un compte ; pas les membres. Une redirection n'est pas une visite de plus.
    let visits = async || sqlx::query_scalar::<_, i64>("SELECT COALESCE(sum(count), 0)::bigint FROM portal_visits").fetch_one(&w.pool).await.unwrap();
    let before = visits().await;
    assert_eq!((to(None).await, to(Some(w.gus)).await, to(Some(w.vic)).await), (yes.clone(), yes.clone(), Value::Null));
    assert_eq!(visits().await - before, 1, "only the member's own reading");
    assert_eq!(w.visit(None, "?copy=1").await.body["redirect"], Value::Null);
    // Mot de passe : demandé sur le domaine. Comptes : c'est le domaine qui renvoie ici.
    let word = Uuid::new_v4().to_string();
    assert_eq!(w.access(w.ana, json!({ "mode": "password", "password": word })).await.status, 204);
    assert_eq!((w.visit(None, "").await.status, to(None).await), (401, yes.clone()));
    assert_eq!(w.at(DOMAIN, None, "GET", "/api/portals/domain", None).await.body.get("redirect"), None);
    assert_eq!(w.access(w.ana, json!({ "mode": "accounts", "scope": "instance" })).await.status, 204);
    assert_eq!((to(None).await, to(Some(w.gus)).await), (Value::Null, Value::Null));
    assert_eq!(w.access(w.ana, json!({ "mode": "link" })).await.status, 204);
    // Refusée par qui publie, seulement.
    let set = async |who, on: bool| w.call(Some(who), "PUT", &w.url("/options"), Some(json!({ "domain_redirect": on }))).await.status;
    assert_eq!((set(w.vic, false).await, set(w.ana, false).await), (403, 204));
    assert_eq!(to(None).await, Value::Null);
    assert_eq!((set(w.ana, true).await, to(None).await), (204, yes));
    // Nouveau domaine, jamais ouvert ; puis plus de domaine : l'ancien lien reprend.
    assert_eq!(w.assign(w.root, w.portal, json!("autre.example.org")).await.status, 200);
    assert_eq!(to(None).await, Value::Null);
    w.at("autre.example.org", None, "GET", "/api/portals/domain", None).await;
    assert_eq!(to(None).await, "http://autre.example.org");
    assert_eq!(w.assign(w.root, w.portal, Value::Null).await.status, 200);
    assert_eq!(to(None).await, Value::Null);
}
