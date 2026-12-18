# looty-bridge

Connects your PC to a Looty instance so a project can use it as its Jupyter (Python, R...) or LaTeX server while the tunnel is up. The bridge opens **one outgoing HTTPS/WebSocket connection** to the instance: no port to open, no firewall change. It speaks tunnel protocol v1 ([`docs/tunnel-protocol.md`](../docs/tunnel-protocol.md), design in [ADR 0020](../docs/adr/0020-pc-tunnel.md)).

Step-by-step guide, troubleshooting and hosting notes: [Use my PC as a Jupyter or R server](https://looty.untypequicode.fr/docs/use/features/pc-tunnel/) and [PC tunnels for hosts](https://looty.untypequicode.fr/docs/host/operate/tunnels/).

Security in short:

- Connecting a Jupyter gives the **editors of the project code execution on that Jupyter** (and with the rights of the user running it). Keep Jupyter's token on and bound to `127.0.0.1`, or use the container below.
- The bridge only serves the services you declare with `--service`, at the address you give. It never builds an address from what the instance sends.
- TLS is strict (built-in Mozilla roots, no way to disable it). Plain `http://` instances are only accepted on loopback, for tests.
- The tunnel token is never printed. Prefer `LOOTY_TOKEN` to `--token` so it stays out of your shell history.

## 1. In Looty

Create a tunnel token for your project (it is shown once, `lty_tun_...`). It expires and can be revoked.

## 2. Run it

Pick one.

### Docker Compose (Jupyter with Python and R included)

From a checkout of the repository:

```sh
cat > .env <<'ENV'
LOOTY_INSTANCE=https://looty.example.org
LOOTY_TOKEN=lty_tun_...
JUPYTER_TOKEN=some-long-random-string
ENV
docker compose -f docker-compose.bridge.yml --profile jupyter up
```

In Looty, give the project the same `JUPYTER_TOKEN`. Services are `jupyter` (Jupyter with Python and R kernels, published on `127.0.0.1:8888` only). Without `--profile jupyter` only the bridge starts, for a Jupyter you already run: set `BRIDGE_SERVICES=jupyter=http://host.docker.internal:8888`. The `latex` profile starts a TeX Live container running `looty-latex-service` (published on `127.0.0.1:8080` only); declare it with `BRIDGE_SERVICES=latex=http://texlive:8080` (or both: `jupyter=http://jupyter:8888,latex=http://texlive:8080`), then attach the tunnel's `latex` service in the LaTeX project.

### Nix

```sh
export LOOTY_TOKEN=lty_tun_...
nix run github:untypequicode/looty#bridge -- --instance https://looty.example.org --service jupyter=http://127.0.0.1:8888
```

The agent is downloaded from the binary cache `looty.cachix.org` instead of compiled, once Nix trusts that cache.
As a regular user, Nix ignores the flake's cache settings (`ignoring the client-specified setting 'trusted-public-keys'`).
On NixOS, add it to your configuration:

```nix
nix.settings = {
  extra-substituters = [ "https://looty.cachix.org" ];
  extra-trusted-public-keys = [ "looty.cachix.org-1:xEEH96rXQvBMpS4Flzu1yAfe1Wt4Pz2nKssc1ga5eYc=" ];
};
```

Elsewhere, add the same two lines to `/etc/nix/nix.conf` (`extra-substituters = …`, `extra-trusted-public-keys = …`) and restart the Nix daemon.
To keep `looty-bridge` on your PATH, use `nix profile add github:untypequicode/looty#bridge` (`nix profile install` on Nix older than 2.27).

### Binary

Download `looty-bridge-<version>-<os>-<arch>` (Linux x86_64 and aarch64, macOS, Windows) from the releases tagged `bridge-v*`, then:

```sh
LOOTY_TOKEN=lty_tun_... ./looty-bridge --instance https://looty.example.org --service jupyter=http://127.0.0.1:8888
```

To start your own Jupyter first: `jupyter lab --no-browser --ServerApp.ip=127.0.0.1 --IdentityProvider.token=<token>`.

The archive also holds `looty-latex-service`, the LaTeX compile service, for a TeX you installed yourself.

### LaTeX with the TeX of your PC, without Docker (Debian, Ubuntu…)

The tunnel does not install LaTeX: it connects the TeX already on your PC to Looty. On Debian or Ubuntu:

```sh
sudo apt install latexmk texlive-latex-extra texlive-fonts-recommended texlive-lang-french biber   # or texlive-full, about 5 GB, for almost every package
tar xzf looty-bridge-<version>-linux-x86_64.tar.gz && cd looty-bridge-<version>-linux-x86_64
./looty-latex-service &                      # listens on 127.0.0.1:8080 only
LOOTY_TOKEN=lty_tun_... ./looty-bridge --instance https://looty.example.org --service latex=http://127.0.0.1:8080
```

Then attach the tunnel's `latex` service in the LaTeX project. When a document needs a package your TeX does not have, Looty names it: install it on the PC (`sudo apt install texlive-…`, or `tlmgr install <package>` with an upstream TeX Live) and compile again. The same works on macOS (MacTeX) and Windows (MiKTeX, `looty-latex-service.exe`).

## Options

| Option | Environment | Meaning |
| --- | --- | --- |
| `--instance URL` | `LOOTY_INSTANCE` | Instance address (`https://...`). |
| `--token T` | `LOOTY_TOKEN` | Tunnel token. `--token-env NAME` reads another variable. |
| `--service NAME=URL` | `LOOTY_SERVICES` (comma separated) | Local service to expose, repeatable. `NAME:KIND=URL` sets the kind (`jupyter`, `latex`, `http`); by default `jupyter` is `jupyter`, `latex` and `tex` are `latex`, others `http`. Only `http://` local URLs. |

Behaviour: reconnects with exponential backoff (1 s to 60 s, with jitter); stops for good when the token is revoked, expired or used by another agent (exit code 1); Ctrl+C closes cleanly. Status lines go to stderr.

Not done yet: `HTTPS_PROXY` support (direct connection only) and an all-in-one `--spawn-jupyter` (use the Compose file).

## Development

```sh
cd bridge
cargo test    # unit tests and an integration test against a fake relay
```

Releases: push a tag `bridge-v<version>` (binaries and the `ghcr.io/untypequicode/looty-bridge` image are built by `.github/workflows/bridge.yml`).

## LaTeX compile service

`looty-latex-service` (second binary of this crate, image `Dockerfile.latex` on top of the official TeX Live image) compiles a LaTeX project sent by the instance with the TeX Live of your PC: latexmk or pdflatex/xelatex/lualatex, shell escape off, a throw-away directory per job, time and size limits, cancellation. Run it without Docker with `looty-latex-service --listen 127.0.0.1:8080` and `--service tex:latex=http://127.0.0.1:8080` on the bridge. Options (environment): `LATEX_LISTEN`, `LATEX_BIN_DIR`, `LATEX_SLOTS` (2), `LATEX_TIMEOUT` (120 s), `LATEX_MAX_TIMEOUT` (300 s), `LATEX_WORK_DIR`. API: section 13 of [`docs/tunnel-protocol.md`](../docs/tunnel-protocol.md). It runs TeX on what it receives: keep it on loopback or a private network.
