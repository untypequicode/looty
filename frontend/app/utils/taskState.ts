import type { Task } from '~/types'

type State = Pick<Task, 'is_completed' | 'validations' | 'wont_do'>

/** J'ai validé ma part (« je ne ferai pas » n'est pas une validation). */
export const validatedBy = (t: State, me?: string | null) => !!me && t.validations.includes(me) && !t.wont_do?.includes(me)

/** Terminée pour moi : pour toute l'équipe, ou dès que j'ai validé ma part. */
export const doneFor = (t: State, me?: string | null) => t.is_completed || validatedBy(t, me)

/** Personnes encore attendues sur les sous-tâches « par personne » ouvertes. */
export function awaitedOn(subtasks: Task[]): string[] {
  const out = new Set<string>()
  for (const s of subtasks) if (s.is_per_person && !s.is_completed) for (const a of s.assignees) if (!s.validations.includes(a)) out.add(a)
  return [...out]
}

/** La tâche parente est validée pour moi seul·e : son bouton n'agit que sur ma part (même règle que le serveur). */
export function togglesOnlyMine(t: Task, subtasks: Task[], me?: string | null): boolean {
  if (t.is_per_person) return true
  if (t.is_completed || !me) return false
  if (validatedBy(t, me)) return true
  const open = subtasks.filter((s) => !s.is_completed)
  const mine = open.filter((s) => s.validations.includes(me))
  const left = open.some((s) => !s.validations.includes(me) && (!s.is_per_person || !s.assignees.length || s.assignees.includes(me)))
  return mine.length > 0 && !left
}
