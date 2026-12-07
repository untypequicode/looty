import { useI18n } from '~/composables/useI18n'

export type DueRelKind = 'today' | 'soon' | 'late' | 'done' | 'cancelled' | 'in'

/** Étiquette relative d'une échéance (J-6, AUJ., RETARD, FAIT, ANNULÉ). Masquée par défaut, affichée par certains thèmes. */
export function useDueRel() {
  const { t } = useI18n()
  return function dueRel(due: string | null | undefined, completed: boolean, cancelled = false): { kind: DueRelKind; text: string } | null {
    if (cancelled) return { kind: 'cancelled', text: t('board.dueRel.cancelled') }
    if (completed) return { kind: 'done', text: t('board.dueRel.done') }
    if (!due) return null
    const d = new Date(due)
    const now = new Date()
    const days = Math.round((new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() - new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime()) / 86400000)
    if (days < 0) return { kind: 'late', text: t('board.dueRel.late') }
    if (days === 0) return { kind: 'today', text: t('board.dueRel.today') }
    return { kind: days === 1 ? 'soon' : 'in', text: t('board.dueRel.in', { n: days }) }
  }
}
