import { ref } from 'vue'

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

export function hostOf(src: string): string {
  try { return new URL(src, location.origin).hostname.replace(/^www\./, '') } catch { return src }
}
