import { ref } from 'vue'
import { translate } from '~/composables/useI18n'

/**
 * Lecture dans un portail (ADR 0028) : un contenu externe (vidéo, image d'un autre site) ne se charge qu'après un
 * clic. Les vues des blocs de l'éditeur, hors de l'arbre des composants du portail, lisent ce drapeau.
 */
export const externalOnClick = ref(false)

/** Adresse servie par un autre site que cette instance. */
export function isExternalUrl(src: string | null | undefined): boolean {
  if (!src) return false
  try { return new URL(src, location.origin).origin !== location.origin && !/^(data|blob):/i.test(src) } catch { return false }
}

/** HTML déjà nettoyé (notebook) : ses images venues d'ailleurs deviennent des liens, rien ne se charge seul. */
export function holdImages(html: string): string {
  if (!externalOnClick.value || !/<img\b/i.test(html)) return html
  const d = new DOMParser().parseFromString(html, 'text/html')
  for (const img of Array.from(d.querySelectorAll('img'))) {
    img.removeAttribute('srcset')
    const src = img.getAttribute('src')
    if (!isExternalUrl(src)) continue
    const a = d.createElement('a')
    a.href = src!
    a.target = '_blank'
    a.rel = 'noopener noreferrer'
    a.textContent = `${img.alt || translate('portal.external.image', { host: hostOf(src!) })}`
    img.replaceWith(a)
  }
  return d.body.innerHTML
}

export function hostOf(src: string): string {
  try { return new URL(src, location.origin).hostname.replace(/^www\./, '') } catch { return src }
}
