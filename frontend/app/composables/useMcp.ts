import { translate } from './useI18n'

/** Clients MCP (GLOSSARY, ADR 0027) : jetons, accords d'écriture et propositions de publication. */
export interface McpToken { id: string; name: string; scope: string; created_at: string; last_used_at?: string | null; expires_at?: string | null; workspace_ids?: string[] | null; include_personal?: boolean }
export interface WriteAgreement { id: string; client: string; workspace_id: string; workspace: string; status: 'pending' | 'active' | 'refused' | 'stopped' | 'expired'; requested_at: string; expires_at?: string | null }
export interface PublicationSummary { id: string; client: string; workspace_id: string; workspace: string; kind: string; target_id: string; title: string; status: 'pending' | 'accepted' | 'refused' | 'expired'; created_at: string; expires_at: string }
/** `text`, `html` et `share_token` : texte ajouté à une page (`page_append`), qui remplace tout (`page_replace`) ou le passage `removed` (`page_edit`). Un portail (`portal`) montre son aperçu de publication. */
export interface Publication extends PublicationSummary { text?: string; removed?: string | null; html?: string | null; share_token?: string | null }
export interface McpOverview { requests: WriteAgreement[]; active: WriteAgreement[]; publications: PublicationSummary[] }

/** « Ethan, via Claude » quand un client MCP a agi pour la personne. */
export function signedVia(name: string, via?: string | null): string {
  return via ? translate('history.via', { name, client: via }) : name
}

export const MCP_TOOLS = ['claude', 'claudeCode', 'vscode', 'codex', 'gemini', 'other'] as const
export type McpTool = (typeof MCP_TOOLS)[number]

/** Configuration à copier dans chaque outil (documentations vérifiées en décembre 2026). */
export function mcpConfig(tool: McpTool, url: string, key: string): string {
  const header = `Authorization: Bearer ${key}`
  switch (tool) {
    case 'claude': return `Bearer ${key}`
    case 'claudeCode': return `claude mcp add --transport http looty ${url} --header "${header}"`
    case 'gemini': return `gemini mcp add --transport http --header "${header}" looty ${url}`
    case 'codex': return `[mcp_servers.looty]\nurl = "${url}"\nhttp_headers = { "Authorization" = "Bearer ${key}" }`
    case 'vscode': return JSON.stringify({
      inputs: [{ type: 'promptString', id: 'looty-key', description: 'Looty', password: true }],
      servers: { looty: { type: 'http', url, headers: { Authorization: 'Bearer ${input:looty-key}' } } },
    }, null, 2)
    default: return header
  }
}
