<script setup lang="ts">
import { Check, X } from 'lucide-vue-next'
import { toast } from '~/composables/useToast'
import { useStudyActions, type StudyAttempt, type StudyCorrection, type StudySet } from '~/composables/useStudy'
import { STUDY_BACKEND, type StudyBackend } from '~/utils/studyLocal'
import { useI18n } from '~/composables/useI18n'

/** Mode utilisation d'un QCM ou d'un questionnaire : réponses, correction, score. */
const props = defineProps<{ set: StudySet }>()
const { t } = useI18n()
const actions = useStudyActions()
/** Portail : correction sans compte, rien n'est enregistré sur le serveur. */
const local = inject<StudyBackend | null>(STUDY_BACKEND, null)

const answers = reactive<Record<string, any>>({})
const result = ref<{ attempt: Pick<StudyAttempt, 'score' | 'max_score'>; correction: StudyCorrection[] } | null>(null)
const started = ref(new Date().toISOString())
const busy = ref(false)

const correction = (id?: string) => result.value?.correction.find((c) => c.item_id === id)
function toggle(id: string, choice: string) {
  const cur: string[] = answers[id] ?? []
  answers[id] = cur.includes(choice) ? cur.filter((x) => x !== choice) : [...cur, choice]
}
/** Réponse attendue : texte brut (réponse libre) ou choix, rendus en Markdown. */
function expected(it: StudySet['items'][number], c?: StudyCorrection): { plain: string; choices: string[] } {
  const a = c?.answer ?? {}
  if (it.type === 'text') return { plain: (a.accepted ?? []).join(' / '), choices: [] }
  const ids: string[] = it.type === 'single' ? [a.choice] : a.choices ?? []
  return { plain: '', choices: (it.choices ?? []).filter((x) => ids.includes(x.id)).map((x) => x.text) }
}
/** Réponse attendue en un seul texte : un `$…$` ne doit pas être coupé entre deux fragments rendus séparément. */
function expectedText(it: StudySet['items'][number], c?: StudyCorrection): string {
  const e = expected(it, c)
  return e.plain || e.choices.join(', ')
}
async function submit() {
  busy.value = true
  try {
    if (local) {
      const r = await local.submit({ ...answers })
      result.value = { attempt: r, correction: r.correction }
    } else result.value = await actions.submitAttempt(props.set.id, { ...answers }, started.value)
  } catch (e) {
    // Avec un compte, `api` a déjà dit l'erreur ; les réponses restent à l'écran dans les deux cas.
    if (local) toast.error(t('portal.study.failed'))
    else throw e
  } finally { busy.value = false }
}
function restart() {
  for (const k of Object.keys(answers)) delete answers[k]
  result.value = null
  started.value = new Date().toISOString()
}
</script>

<template>
  <div class="pl">
    <div v-if="result" class="pl-score">{{ t('study.score', { score: result.attempt.score, max: result.attempt.max_score }) }}</div>
    <article v-for="(it, i) in set.items" :key="it.id" class="pl-q" :class="{ ok: correction(it.id)?.correct === true, ko: correction(it.id)?.correct === false }">
      <div class="pl-prompt"><b>{{ i + 1 }}.</b> <RichMarkdown :src="it.prompt" mode="auto" /></div>
      <template v-if="it.type === 'single' || it.type === 'multi'">
        <label v-for="c in it.choices ?? []" :key="c.id" class="pl-choice">
          <input v-if="it.type === 'single'" v-model="answers[it.id!]" type="radio" :value="c.id" :name="`q-${it.id}`" :disabled="!!result">
          <input v-else type="checkbox" :checked="(answers[it.id!] ?? []).includes(c.id)" :disabled="!!result" @change="toggle(it.id!, c.id)">
          <RichMarkdown :src="c.text" mode="inline" />
        </label>
      </template>
      <UiInput v-else v-model="answers[it.id!]" :placeholder="t('study.typeAnswer')" :disabled="!!result" :aria-label="t('study.yourAnswer')" />
      <div v-if="result" class="pl-fix">
        <span v-if="correction(it.id)?.correct === true" class="good"><Check :size="14" /> {{ t('study.right') }}</span>
        <span v-else-if="correction(it.id)?.correct === false" class="bad"><X :size="14" /> {{ t('study.wrong') }} · {{ t('study.expected') }} : <RichMarkdown :src="expectedText(it, correction(it.id))" mode="inline" /></span>
        <span v-else class="faint">{{ t('study.unscored') }} · <RichMarkdown :src="expectedText(it, correction(it.id))" mode="inline" /></span>
        <RichMarkdown v-if="correction(it.id)?.explanation" class="faint" :src="correction(it.id)!.explanation!" />
      </div>
    </article>
    <div class="pl-actions">
      <UiButton v-if="!result" variant="primary" :loading="busy" @click="submit">{{ t('study.submit') }}</UiButton>
      <UiButton v-else @click="restart">{{ t('study.restart') }}</UiButton>
    </div>
  </div>
</template>

<style scoped>
.pl { display: flex; flex-direction: column; gap: 16px; max-width: 680px; margin-inline: auto; width: 100%; }
.pl-score { font-family: var(--font-display); font-size: 28px; font-weight: 600; font-variant-numeric: tabular-nums; }
.pl-q { padding: 20px; border: 1px solid var(--border); background: var(--bg-card); box-shadow: var(--shadow-card); border-radius: var(--r-md); display: flex; flex-direction: column; gap: 10px; }
.pl-q.ok { border-color: var(--green); }
.pl-q.ko { border-color: var(--red); }
.pl-prompt { display: flex; gap: 8px; font-family: var(--font-display); font-size: 18px; font-weight: 600; line-height: 1.35; }
.pl-prompt b { font-family: var(--font-mono); font-size: var(--fs-sm); color: var(--text-2); padding-top: 4px; }
.pl-prompt > :last-child { flex: 1; min-width: 0; }
.pl-choice { display: flex; align-items: center; gap: 10px; padding: 10px 20px; margin-inline: -20px; border-top: 1px solid var(--border); font-size: var(--fs-md); cursor: pointer; }
.pl-choice:hover { background: var(--bg-hover); }
.pl-choice:focus-within { outline: 2px solid var(--accent); outline-offset: -2px; }
.pl-choice input { accent-color: var(--accent); }
.pl-fix { font-size: var(--fs-sm); display: flex; flex-direction: column; gap: 4px; padding-top: 10px; border-top: 1px solid var(--border); }
.pl-fix .good { color: var(--green); display: inline-flex; align-items: center; gap: 4px; }
.pl-fix .bad { color: var(--red); display: inline-flex; align-items: center; gap: 4px; flex-wrap: wrap; }
.pl-actions { display: flex; justify-content: flex-end; }
</style>
