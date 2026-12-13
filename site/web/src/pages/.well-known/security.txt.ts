// Contact pour signaler une faille (RFC 9116) : les avis de sécurité privés de GitHub. « Expires » est recalculé à
// chaque construction (un an), il ne périme donc pas tant que le site est reconstruit.
import type { APIRoute } from 'astro'
import { REPO } from '../../i18n'

export const GET: APIRoute = ({ site }) => {
  const expires = new Date(Date.now() + 365 * 24 * 3600 * 1000).toISOString().replace(/\.\d+Z$/, 'Z')
  const body = `Contact: ${REPO}/security/advisories/new\nExpires: ${expires}\nPreferred-Languages: fr, en\nCanonical: ${new URL('/.well-known/security.txt', site).href}\n`
  return new Response(body, { headers: { 'Content-Type': 'text/plain; charset=utf-8' } })
}
