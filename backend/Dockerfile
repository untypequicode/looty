# Numéro de version neutralisé : sinon chaque nouvelle version invaliderait la couche des dépendances ci-dessous.
FROM rust:slim-trixie AS manifest
WORKDIR /m
COPY . /src
# Les Cargo.toml de crates/ gardent leur dossier. Seul leur contenu compte pour le cache de l'étape suivante.
RUN cd /src && cp --parents Cargo.toml Cargo.lock crates/*/Cargo.toml /m/
RUN sed -i 's/\r$//; /^name = "backend"$/{n;s/^version = .*/version = "0.0.0"/}' Cargo.toml Cargo.lock \
 && [ "$(grep -c '^version = "0.0.0"$' Cargo.toml)" = 1 ] && [ "$(grep -A1 '^name = "backend"$' Cargo.lock | tail -1)" = 'version = "0.0.0"' ]

FROM rust:slim-trixie AS builder
WORKDIR /app
RUN apt-get update && apt-get install -y pkg-config libssl-dev
# Compilation plus rapide, pour un serveur un peu moins optimisé et un binaire plus gros :
# docker build --build-arg RELEASE_LTO=off --build-arg RELEASE_CODEGEN_UNITS=16
# Aucun des deux ne réduit la mémoire nécessaire (plus de 4 Go).
ARG RELEASE_LTO=thin
ARG RELEASE_CODEGEN_UNITS=1
ENV CARGO_PROFILE_RELEASE_LTO=$RELEASE_LTO CARGO_PROFILE_RELEASE_CODEGEN_UNITS=$RELEASE_CODEGEN_UNITS
# Dépendances d'abord (couche en cache tant qu'elles ne changent pas) : seul le code du serveur
# est recompilé à chaque commit. Les crates factices sont nettoyées (cargo clean --workspace, indépendant de l'organisation de target/) pour que cargo reconstruise le vrai code.
COPY --from=manifest /m/ ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs \
 && for c in crates/*; do mkdir "$c/src" && : > "$c/src/lib.rs"; done \
 && cargo build --release --locked \
 && cargo clean --release --workspace \
 && rm -rf src crates/*/src
COPY . .
RUN cargo build --release --locked

FROM debian:trixie-slim
WORKDIR /app
# Compilation des projets LaTeX sur le serveur (TeX Live, ~1 Go).
# xz-utils : `tlmgr --usermode` ajoute les paquets manquants dans uploads/latex (ADR 0025).
# texlive-font-utils et ghostscript : epstopdf convertit les images EPS avant la compilation (pas de shell escape).
# Image plus légère sans : docker build --build-arg WITH_LATEX=0
# fonts-dejavu-core : les textes d'un dessin rendu en image pour un client MCP (sans police, ils disparaissent).
ARG WITH_LATEX=1
RUN apt-get update && apt-get install -y --no-install-recommends libssl3t64 ca-certificates fonts-dejavu-core \
 && if [ "$WITH_LATEX" = "1" ]; then apt-get install -y --no-install-recommends \
      texlive-latex-base texlive-latex-recommended texlive-latex-extra texlive-fonts-recommended \
      texlive-lang-french texlive-lang-english texlive-xetex texlive-luatex texlive-bibtex-extra texlive-science texlive-pictures biber lmodern \
      xz-utils texlive-font-utils ghostscript; fi \
 && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/backend /app/backend
COPY THIRD_PARTY_NOTICES.txt ./
# `docker compose exec backend looty doctor` : diagnostic de l'installation.
RUN ln -s /app/backend /usr/local/bin/looty
# Les outils TeX traitent des fichiers de membres : le serveur les lance sous cet utilisateur, sans accès à ses secrets (src/latex.rs).
RUN useradd --system --uid 10002 --user-group --no-create-home --shell /usr/sbin/nologin latex
ENV LATEX_UID=10002
EXPOSE 8080
CMD ["/app/backend"]
