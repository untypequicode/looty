import type { CardState, Rating, StudyCorrection } from '../composables/useStudy.ts'

/**
 * Entraînement dans un portail (ADR 0028) : la progression reste dans le navigateur du visiteur, pour tout le monde.
 * Calculs purs et lecture tolérante de ce qui y est gardé.
 */
export interface StudyResult { at: string; score: number; max: number }
export interface LocalProgress { cards: Record<string, Omit<CardState, 'item_id'>>; results: StudyResult[] }

export const progressKey = (item: string) => `looty.portal.study.${item}`
const MAX_RESULTS = 20

export function readProgress(raw: string | null): LocalProgress {
  const empty: LocalProgress = { cards: {}, results: [] }
  try {
    const v = JSON.parse(raw ?? '') as Partial<LocalProgress> | null
    if (!v || typeof v !== 'object') return empty
    const cards = Object.fromEntries(Object.entries(v.cards ?? {}).filter(([, c]) => c && Number.isFinite(c.ease) && Number.isFinite(c.interval_days) && !Number.isNaN(Date.parse(c.due_at))))
    const results = (Array.isArray(v.results) ? v.results : []).filter((r) => r && Number.isFinite(r.score) && Number.isFinite(r.max))
    return { cards, results }
  } catch { return empty }
}

/** Répétition espacée : la même règle que le serveur (`next_review`, backend/src/study.rs). */
export function nextReview(prev: Pick<CardState, 'ease' | 'interval_days'> | undefined, rating: Rating, now = Date.now()): Omit<CardState, 'item_id'> {
  const ease = prev?.ease ?? 2.5
  const days = prev?.interval_days ?? 0
  const [e, i] = rating === 'again' ? [Math.max(1.3, ease - 0.2), 0]
    : rating === 'hard' ? [Math.max(1.3, ease - 0.15), Math.max(1, Math.round(days * 1.2))]
      : rating === 'good' ? [ease, Math.max(1, Math.round(days * ease))]
        : [Math.min(3.5, ease + 0.15), Math.max(4, Math.round(days * ease * 1.3))]
  return { ease: e, interval_days: i, due_at: new Date(now + (i ? i * 86_400_000 : 600_000)).toISOString() }
}

export const addResult = (p: LocalProgress, r: StudyResult): LocalProgress => ({ ...p, results: [r, ...p.results].slice(0, MAX_RESULTS) })

/** Ce que l'écran d'entraînement demande, quand ce n'est pas le compte de la personne qui répond. */
export interface StudyBackend {
  cards: () => CardState[]
  review: (item: string, rating: Rating) => void
  submit: (answers: Record<string, unknown>) => Promise<{ score: number; max_score: number; correction: StudyCorrection[] }>
}
export const STUDY_BACKEND = Symbol('looty-study-backend')
