---
title: "Portals on their own domain"
seoTitle: "Give a Looty portal its own domain name"
description: "Serve a Looty portal on its own domain name: DNS record, HTTPS certificate, Caddy and Traefik configuration, and what does or does not answer there."
---

A [portal](/docs/use/features/portals/) can have its own address, such as `courses.example.org`. Only an **instance administrator** can give one, because it also takes a DNS record, a certificate and a route in your reverse proxy.

On that domain, **only the portal answers**: no sign-in, API, MCP, webhooks, live updates or files of Looty, not even to someone who sends their session. The usual address of the portal still works, and leads visitors to the domain.

:::caution
This address is not secret: domain names can be guessed, and certificates are listed publicly. Without a password, everyone can read the portal. Search engines are still asked to ignore it, unless the portal allows them.
:::

| Access to the portal | On its domain |
|---|---|
| Anyone with the address | Opens directly |
| Password | Asks for the password |
| Accounts | Sends visitors to the usual address of Looty, where they sign in |

## 1. DNS

Point the domain to the machine that runs your reverse proxy, the same one as Looty:

```text
courses.example.org.  CNAME  looty.example.org.
```

Use `A` and `AAAA` records with the machine's addresses if the domain cannot hold a `CNAME` (the root of a domain, for example). Wait until `dig +short courses.example.org` gives the right address: the certificate depends on it.

Prefer a domain that serves nothing else. The address of the instance is refused.

## 2. Reverse proxy and certificate

Send the **whole domain to the `frontend` service, port 3000**, and nothing to the two others. It passes what the portal needs to the server. `BASE_URL` and `APP_DOMAIN` do not change.

### With Caddy

Add a block to the `Caddyfile`, next to the one of the instance:

```text
courses.example.org {
	reverse_proxy frontend:3000
}
```

Then load it. Caddy gets the certificate by itself:

```sh
docker compose exec caddy caddy reload --config /etc/caddy/Caddyfile
```

If your editor replaced the file instead of changing it, the container still sees the old one: use `docker compose restart caddy`. Keep a copy of the block: replacing the `Caddyfile` during an upgrade removes it.

### With Traefik

Add a router to the `frontend` service, in a `docker-compose.override.yml` file next to `docker-compose.yml`. Replace `looty` with your `APP_NAME`:

```yaml
services:
  frontend:
    labels:
      - "traefik.http.routers.looty-courses.rule=Host(`courses.example.org`)"
      - "traefik.http.routers.looty-courses.service=looty-web"
      # The same entry point and certificate resolver as the looty-web router:
      - "traefik.http.routers.looty-courses.entrypoints=websecure"
      - "traefik.http.routers.looty-courses.tls.certresolver=letsencrypt"
```

Leave out the last two lines if your entry point already sets them for every router. If you start Compose with `-f`, add this file to the command. Then:

```sh
docker compose up -d frontend
```

For several portals, add one router per domain, each with its own name.

### With another proxy

Send the domain to port 3000 of `frontend` and forward the `Host`, `X-Forwarded-For` and `X-Forwarded-Proto` headers. `Host` must be the domain the visitor asked for: this is how Looty knows which portal to show. With nginx:

```nginx
server {
    listen 443 ssl;
    server_name courses.example.org;
    # ssl_certificate and ssl_certificate_key for this domain
    client_max_body_size 25m;
    location / {
        proxy_pass http://frontend:3000;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $remote_addr;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}
```

## 3. Give the domain to the portal

Do this **before** the proxy serves the domain if you can: until then, the domain would show the sign-in page of Looty.

- From the portal: **Access** tab, *Domain name*.
- From **Administration > Users & workspaces > Public links**, with the globe button of a portal that is online.

Then open `https://courses.example.org`. The change can take ten seconds. To check that nothing else answers:

```sh
curl -s -o /dev/null -w '%{http_code}\n' https://courses.example.org/api/health   # 404
```

## The old link

Visitors who open the usual address are sent to the domain, at the same document. This starts once the domain has been opened for the first time, so a DNS or proxy mistake does not close the portal. Turn it off in the **Access** tab, *Redirect the old link to the domain*.

- Training progress and offline copies stay in the browser for one address: they start again on the domain. Turn the redirection off if visitors are in the middle of a training.
- The password is asked once more.
- Workspace members, signed in at the usual address, stay there. So does everyone when the portal is for accounts.

## Take a domain back

**Remove the domain**, in the same places. The portal stays open at its usual address, which stops redirecting.

A domain that was removed, or whose portal was deleted, stays listed in **Administration > Users & workspaces > Public links** and shows nothing, neither a portal nor Looty. Once its DNS record or its route is gone, **Forget** takes it off the list. Forgetting it while it still leads to your server would open the whole of Looty there.

## Good to know

- An unpublished, ended or offline portal says it is not available, on its domain too.
- Changing the portal's secret address does not change its domain.
- Nobody is signed in on the domain: workspace members enter the password like everyone else, and their visits are counted.
- The session cookie of Looty never reaches this domain. The only cookie there remembers, for 30 days, that the password was given.
- The domain must use HTTPS when `BASE_URL` does: otherwise the password is asked again on every page.
