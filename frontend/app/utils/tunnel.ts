/**
 * Tunnel PC (ADR 0020, docs/tunnel-protocol.md) : logique pure de l'interface, sans Vue ni réseau.
 * Lignes de lancement de l'agent `looty-bridge`, phase affichée, durées d'interrogation.
 */
export interface TunnelLive {
  connected?: boolean
  usable?: boolean
  latency_ms?: number | null
  agent?: string
  service?: string | null
  services?: { name: string; kind: string }[]
}

export type TunnelPhase = 'waiting' | 'connected' | 'disconnected' | 'unusable'

export interface BridgeService { name: string; url: string }
export interface BridgeCommands { nix: string; nixInstall: string; compose: string; binary: string }

export const BRIDGE_FLAKE = 'github:untypequicode/looty#bridge'
export const BRIDGE_COMPOSE_FILE = 'docker-compose.bridge.yml'
export const REPO_URL = 'https://github.com/untypequicode/looty'
export const RELEASES_URL = `${REPO_URL}/releases`
export const COMPOSE_URL = `${REPO_URL}/blob/main/${BRIDGE_COMPOSE_FILE}`
export const DEFAULT_JUPYTER_URL = 'http://127.0.0.1:8888'
export const DEFAULT_LATEX_URL = 'http://127.0.0.1:8080'

/** Adresse de l'instance sans barre finale (celle que l'agent reçoit dans `--instance`). */
export function instanceUrl(origin: string): string {
  return origin.trim().replace(/\/+$/, '')
}

/** Guillemets simples seulement quand le texte en a besoin (shell POSIX). */
export function shellQuote(s: string): string {
  return /^[A-Za-z0-9_@%+=:,./-]+$/.test(s) ? s : `'${s.replace(/'/g, `'\\''`)}'`
}

/** Nom de service accepté par le protocole : 1 à 32 caractères parmi a-z, 0-9, - et _. */
export function validServiceName(s: string): boolean {
  return /^[a-z0-9_-]{1,32}$/.test(s)
}

/** Adresse locale d'un service : http(s) uniquement, sans jeton ni identifiants dans l'adresse. */
export function validLocalUrl(raw: string): boolean {
  try {
    const u = new URL(raw.trim())
    return (u.protocol === 'http:' || u.protocol === 'https:') && !u.username && !u.password && !u.search
  } catch {
    return false
  }
}

/**
 * Lignes à copier : `nix run` (sans installation), `nix profile install` (installe `looty-bridge` une fois, à lancer
 * ensuite avec la ligne `binary`), Docker Compose et binaire téléchargé.
 */
export function bridgeCommands(instance: string, token: string, services: BridgeService[], jupyterToken?: string): BridgeCommands {
  const flags = [`--instance ${shellQuote(instance)}`, `--token ${shellQuote(token)}`, ...services.map((s) => `--service ${shellQuote(`${s.name}=${s.url}`)}`)].join(' ')
  const env = [`LOOTY_INSTANCE=${shellQuote(instance)}`, `LOOTY_TOKEN=${shellQuote(token)}`]
  // Compose : les services se règlent dans docker-compose.bridge.yml (adresses locales vues du conteneur) ; seuls l'instance et le jeton passent par l'environnement.
  return {
    nix: `nix run ${BRIDGE_FLAKE} -- ${flags}`,
    nixInstall: `nix profile install ${BRIDGE_FLAKE}`,
    // Avec le jeton Jupyter : le profil `jupyter` du fichier démarre Jupyter dans un conteneur avec ce jeton.
    compose: jupyterToken
      ? `${env.join(' ')} JUPYTER_TOKEN=${shellQuote(jupyterToken)} docker compose -f ${BRIDGE_COMPOSE_FILE} --profile jupyter up`
      : `${env.join(' ')} docker compose -f ${BRIDGE_COMPOSE_FILE} up`,
    binary: `looty-bridge ${flags}`,
  }
}

/** Jeton du Jupyter du PC, créé dans le navigateur avec le tunnel puis gardé chiffré par le serveur Looty. */
export function newJupyterToken(): string {
  const b = new Uint8Array(24)
  crypto.getRandomValues(b)
  return Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('')
}

/**
 * Lancement de Jupyter sur le PC avec ce jeton, sur le port de l'adresse locale du tunnel (8888 par défaut).
 * Sans jeton, Jupyter refuse de démarrer un noyau pour une requête relayée (protection XSRF) : le jeton est obligatoire.
 * `nix` : dans un environnement `nix shell` (JupyterLab seul ; les bibliothèques s'ajoutent à cet environnement).
 */
export function jupyterCommand(localUrl: string, token: string, nix = false): string {
  let port = '8888'
  try {
    const u = new URL(localUrl.trim())
    if (u.port) port = u.port
  } catch {}
  const line = `jupyter lab --no-browser --ServerApp.ip=127.0.0.1 --ServerApp.port=${port} --IdentityProvider.token=${shellQuote(token)}`
  return nix ? `nix shell nixpkgs#python3Packages.jupyterlab --command ${line}` : line
}

/**
 * Phase affichée. `fresh` : le jeton vient d'être créé dans cette fenêtre et l'agent ne s'est pas encore connecté
 * (« en attente de l'agent ») ; sinon un tunnel hors ligne est « déconnecté ».
 */
export function tunnelPhase(t: TunnelLive | null | undefined, fresh: boolean): TunnelPhase {
  if (!t) return 'waiting'
  if (t.usable === false) return 'unusable'
  if (t.connected) return 'connected'
  return fresh ? 'waiting' : 'disconnected'
}

/** Délai avant la prochaine interrogation du statut (léger : 3 s en attente, 10 s une fois connecté). */
export function pollDelay(phase: TunnelPhase): number {
  return phase === 'waiting' ? 3000 : phase === 'connected' ? 10000 : 5000
}

export function formatLatency(ms: number | null | undefined): string {
  return ms == null ? '' : `${Math.max(0, Math.round(ms))} ms`
}

/** Nom de machine affiché : le texte de l'agent sans le numéro de version (« looty-bridge/0.1.0 linux-x86_64 » → « linux-x86_64 »). */
export function machineLabel(agent: string | undefined): string {
  if (!agent) return ''
  const parts = agent.trim().split(/\s+/)
  return parts.length > 1 ? parts.slice(1).join(' ') : agent.trim()
}
