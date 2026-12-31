---
title: "Detailed install"
seoTitle: "Install Looty with Docker Compose, Traefik or NixOS"
description: "Detailed Looty install with Docker Compose: behind Caddy, Traefik or another reverse proxy, or on NixOS, with version pinning and rendered compose files."
---

The compose files are rendered from `deploy/templates/` by `deploy/render.sh`; edit the templates, not the rendered files. Pin a version with `LOOTY_VERSION=<x.y.z>` in `.env`.

## With Caddy (no existing proxy)

Follow the [quick install](/docs/host/quick-install/). The `Caddyfile` routes everything and gets HTTPS certificates.

## With Traefik

Take only the compose file; routing is in its labels:

```sh
curl -LO https://github.com/untypequicode/looty/releases/latest/download/docker-compose.yml
curl -o .env https://raw.githubusercontent.com/untypequicode/looty/main/.env.example
```

By default the labels set no entry point or certificate: Traefik must reach the stack's network and serve HTTPS on its entry points, for example `--entrypoints.websecure.http.tls.certResolver=<resolver>`. `APP_NAME` and `APP_DOMAIN` in `.env` name the routers and the host rule.

To have the labels carry the names of your Traefik, fill in the **Your Traefik** section of the [configuration generator](/install/) (or pass `--traefik-network`, `--traefik-entrypoint` and `--traefik-resolver` to `install.sh`). The generated files then contain `TRAEFIK_ENTRYPOINT` (router entry point), `TRAEFIK_CERT_RESOLVER` (certificate resolver) and `TRAEFIK_NETWORK` (existing external Docker network, which the services join and the `traefik.docker.network` label names). See the [environment reference](/docs/reference/environment/).

### Several Looty stacks on one Traefik network

If Traefik reaches your stacks through a shared external network (for example `traefik-public`) and you attach the services of two Looty stacks to it, Docker answers the bare name `backend` with the addresses of every stack. A service of one stack can then reach the backend of the other and get 401 errors (the editor fails to connect, for instance). The compose files avoid this: each stack reaches its own services by names that include `APP_NAME`, `${APP_NAME}-backend` and `${APP_NAME}-collaboration`, which are set as network aliases and used by `BACKEND_URL` and `COLLAB_URL`.

- Give every stack its own `APP_NAME` in `.env` (for example `looty` and `looty-demo`); the demo compose file uses `looty-demo`.
- Attach to the shared network only the services Traefik must reach (usually all three), and never declare a generic alias such as `backend` on it.
- Keep `postgres` off the shared network.

## Behind another reverse proxy

Use the Traefik compose file and route, with WebSockets enabled:

| Path | Target |
|---|---|
| `/api`, `/uploads`, `/pages`, `/dav`, `/.well-known/caldav` | backend, port 8080 |
| `/collab` | collaboration, port 8082, **prefix stripped** |
| everything else | frontend, port 3000 |

The `Caddyfile` is a working example. Forward the `Host` and `X-Forwarded-*` headers. To serve a portal on another domain, see [Portals on their own domain](/docs/host/portal-domains/).

### Addresses called by other services

If your proxy asks people to sign in before they reach Looty (Authelia, Authentik, Cloudflare Access…) or filters by address, let these paths through. Looty checks each of these calls itself.

| Path | Called by | Checked with | If blocked |
|---|---|---|---|
| `/api/hooks/github` | GitHub | signature of the message | issues are updated every five minutes instead of at once |
| `/api/github/webhook` | GitHub, for apps created before 0.123.0 | signature of the message | same |
| `/api/hooks/board/…` | [incoming webhooks](/docs/use/features/incoming-webhooks/) | secret in the address | no task is created |
| `/api/mcp` | [Claude and other tools](/docs/use/features/ai-tools/) | key in `Authorization` | the tool cannot connect |
| `/api/ics/…` | calendar subscriptions | secret in the address | the calendar no longer updates |
| `/dav`, `/.well-known/caldav` | CalDAV apps | app password | synchronization stops |
| `/api/tunnels/agent` | [PC tunnels](/docs/host/operate/tunnels/) | tunnel token in `Authorization` | the computer cannot connect |

Forward the `Authorization` and `X-Hub-Signature-256` headers and the body without changing them: a rewritten body no longer matches its signature. Some addresses hold a secret (`/api/hooks/board/`, `/api/ics/`): hide them in your proxy's logs if other people read them.

The Android and desktop apps use the rest of `/api`: a sign-in page in front of all of Looty stops them from working.

To exempt webhooks and MCP from a sign-in page:

```text
# Caddy, with Authelia
looty.example.org {
	@login not path /api/hooks/* /api/github/webhook /api/mcp /api/mcp/*
	forward_auth @login authelia:9091 {
		uri /api/authz/forward-auth
	}
	# then the routing of the Caddyfile provided
}
```

```nginx
# nginx, next to the locations protected by auth_request
location ~ ^/api/(hooks/|github/webhook$|mcp(/|$)) {
    auth_request off;
    # Images sent through MCP: 10 MB, slightly more in base64.
    client_max_body_size 20m;
    proxy_pass http://backend:8080;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-For $remote_addr;
    proxy_set_header X-Forwarded-Proto $scheme;
}
```

```yaml
# Traefik, labels of the backend service: a router without the sign-in middleware. Replace looty with your APP_NAME, and copy the entrypoints and tls labels of the looty-api router.
- "traefik.http.routers.looty-hooks.rule=Host(`looty.example.org`) && (PathPrefix(`/api/hooks/`) || Path(`/api/github/webhook`) || PathPrefix(`/api/mcp`))"
- "traefik.http.routers.looty-hooks.priority=1000"
- "traefik.http.routers.looty-hooks.service=looty-api"
```

#### On a separate domain

An instance reachable only from your network can still receive webhooks: give them their own public domain, which leads to these paths and nothing else.

```text
hooks.example.org {
	@integrations path /api/hooks/* /api/github/webhook /api/mcp /api/mcp/*
	handle @integrations {
		reverse_proxy backend:8080
	}
	# Everything else stays private.
	handle {
		respond 404
	}
}
```

Then set `INTEGRATIONS_BASE_URL=https://hooks.example.org` in `.env` and restart. Looty shows this address for new webhooks, for MCP and to GitHub when the app is created. Addresses already given to a tool do not change by themselves: update them there. For an existing GitHub app, change the *Webhook URL* in its settings on GitHub.

*Administration > Health & statistics > Diagnostic* checks that Looty answers at each of these addresses, including the one GitHub really calls. The check starts from the server: it does not prove that they are open from the internet.

### Timeouts and long-lived connections

Live editing (`/collab`) and notifications (`/api/ws`) are WebSockets that stay open for hours. The collaboration server sends a ping every 15 seconds, but a proxy that cuts connections on its own timer still produces periodic disconnects (typically every minute or two) that leave pages read-only until they reconnect. Raise these limits:

- **Traefik**: set the entry point timeouts, for example `--entrypoints.websecure.transport.respondingTimeouts.readTimeout=0` and `--entrypoints.websecure.transport.respondingTimeouts.idleTimeout=300s` (a 60 s read timeout and a 120 s idle timeout cut idle WebSockets).
- **nginx**: `proxy_read_timeout 3600s;` and `proxy_send_timeout 3600s;` on the `/collab` and `/api/ws` locations, with `proxy_http_version 1.1` and the `Upgrade` / `Connection` headers.
- **Cloudflare**: a proxied connection with no traffic for 100 seconds is closed. The 15-second ping keeps it alive, but do not put the WebSocket paths behind a rule that buffers or rewrites them.

## NixOS

The flake provides a NixOS module, `services.looty`: see [NixOS](/docs/host/nixos/).
