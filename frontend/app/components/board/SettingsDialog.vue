<script setup lang="ts">
import { Trash2, Plus, LayoutTemplate, ChevronDown } from 'lucide-vue-next'
import type { Board, Label } from '~/types'
import { useWorkspace } from '~/composables/useWorkspace'
import { saveAsTemplate } from '~/composables/useTemplates'
import { useBoardActions, LABEL_COLORS } from '~/composables/useBoard'
import { useI18n } from '~/composables/useI18n'
import { toast } from '~/composables/useToast'

const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{ board: Board }>()
const { t } = useI18n()
const boardId = computed(() => props.board.id)
const { isAdmin, workspace } = useWorkspace()
/** Un tableau personnel ne devient jamais un modèle ; seuls les administrateurs de l'espace en enregistrent. */
const canSaveTemplate = computed(() => isAdmin.value && !props.board.private_to && !workspace.data.value?.personal)
const { saveAutomations, createLabel, updateLabel, deleteLabel } = useBoardActions(boardId)

const tab = ref<'automations' | 'labels'>('automations')
const doneColumn = ref<string>('')
const autoValidate = ref(false)
const applySub = ref(false)

watch(open, (v) => {
  if (!v) return
  doneColumn.value = props.board.automations?.on_complete_move_to ?? ''
  autoValidate.value = !!props.board.automations?.auto_validate_on_move
  applySub.value = !!props.board.automations?.apply_to_subtasks
})

async function save() {
  await saveAutomations({ on_complete_move_to: doneColumn.value || null, auto_validate_on_move: autoValidate.value, apply_to_subtasks: applySub.value })
  toast.success(t('common.saved'))
}

const columnItems = computed(() => [{ value: '', label: t('board.noDoneColumn') }, ...props.board.columns.map((c) => ({ value: c.id, label: c.name }))])

// Labels
const newName = ref('')
const newColor = ref<string>(LABEL_COLORS[0]!)
async function addLabel() {
  if (!newName.value.trim()) return
  await createLabel(newName.value.trim(), newColor.value)
  newName.value = ''
  newColor.value = LABEL_COLORS[(props.board.labels.length + 1) % LABEL_COLORS.length]!
}
async function rename(l: Label, name: string) {
  if (name.trim() && name.trim() !== l.name) await updateLabel(l.id, name.trim(), l.color)
}
async function recolor(l: Label, color: string) {
  await updateLabel(l.id, l.name, color)
}
const colorOpen = ref<Record<string, boolean>>({})
</script>

<template>
  <UiDialog v-model:open="open" :title="t('board.settings')" :width="560">
    <UiSegmented v-model="tab" size="md" :options="[{ value: 'automations', label: t('board.automations') }, { value: 'labels', label: t('task.labels') }]" />

    <div v-if="tab === 'automations'" class="pane">
      <div class="field">
        <label class="field-label">{{ t('keywords.label') }}</label>
        <AppKeywords kind="board" :id="board.id" class="kw-field" />
        <p class="field-hint">{{ t('keywords.hint') }}</p>
      </div>
      <div class="field">
        <label class="field-label">{{ t('board.doneColumn') }}</label>
        <UiCombobox v-model="doneColumn" :items="columnItems" :width="280">
          <button class="select"><span class="truncate">{{ columnItems.find((c) => c.value === doneColumn)?.label }}</span><ChevronDown :size="14" class="select-ic" /></button>
        </UiCombobox>
        <p class="field-hint">{{ t('board.doneColumnHint') }}</p>
      </div>
      <div class="opts">
        <label class="opt">
          <span><span class="opt-title">{{ t('board.autoValidate') }}</span><span class="opt-hint">{{ t('board.autoValidateHint') }}</span></span>
          <UiSwitch v-model="autoValidate" :disabled="!doneColumn" />
        </label>
        <label class="opt">
          <span><span class="opt-title">{{ t('board.applySubtasks') }}</span><span class="opt-hint">{{ t('board.applySubtasksHint') }}</span></span>
          <UiSwitch v-model="applySub" :disabled="!doneColumn" />
        </label>
      </div>
      <div class="actions"><UiButton variant="primary" @click="save">{{ t('common.save') }}</UiButton></div>
      <div v-if="canSaveTemplate" class="field tpl">
        <label class="field-label">{{ t('tpl.nav') }}</label>
        <div><UiButton size="sm" :icon="LayoutTemplate" @click="saveAsTemplate(board.workspace_id, 'board', board.id, board.name)">{{ t('tpl.saveAs') }}</UiButton></div>
        <p class="field-hint">{{ t('tpl.saveBoardHint') }}</p>
      </div>
    </div>

    <div v-else class="pane">
      <div class="lbl-list">
        <div v-for="l in board.labels" :key="l.id" class="lbl">
          <UiPopover v-model:open="colorOpen[l.id]" :width="196">
            <template #trigger><button class="swatch" :style="{ background: l.color }" :aria-label="t('board.labelColor')" /></template>
            <div class="palette">
              <button v-for="c in LABEL_COLORS" :key="c" class="swatch lg" :class="{ on: c === l.color }" :style="{ background: c }" :aria-label="c" :aria-pressed="c === l.color" @click="recolor(l, c); colorOpen[l.id] = false" />
            </div>
          </UiPopover>
          <input class="lbl-name" :value="l.name" :aria-label="t('task.labels')" @change="rename(l, ($event.target as HTMLInputElement).value)" @keydown.enter="($event.target as HTMLInputElement).blur()" />
          <UiButton size="sm" variant="ghost" :icon="Trash2" :aria-label="t('common.delete')" @click="deleteLabel(l)" />
        </div>
        <p v-if="!board.labels.length" class="lbl-empty">{{ t('board.noLabels') }}</p>
        <form class="lbl new" @submit.prevent="addLabel">
          <UiPopover v-model:open="colorOpen.__new" :width="196">
            <template #trigger><button type="button" class="swatch" :style="{ background: newColor }" :aria-label="t('board.labelColor')" /></template>
            <div class="palette">
              <button v-for="c in LABEL_COLORS" :key="c" type="button" class="swatch lg" :class="{ on: c === newColor }" :style="{ background: c }" :aria-label="c" :aria-pressed="c === newColor" @click="newColor = c; colorOpen.__new = false" />
            </div>
          </UiPopover>
          <input v-model="newName" class="lbl-name" :placeholder="t('board.newLabel')" />
          <UiButton size="sm" type="submit" :icon="Plus" :disabled="!newName.trim()">{{ t('common.add') }}</UiButton>
        </form>
      </div>
    </div>
  </UiDialog>
</template>

<style scoped>
.pane { margin-top: 16px; display: flex; flex-direction: column; gap: 16px; }
.select {
  display: flex; align-items: center; gap: 8px; height: 32px; padding: 0 10px; min-width: 240px; border-radius: var(--r-sm);
  border: 1px solid var(--border-strong); background: var(--bg-input); color: var(--text); text-align: left;
}
.select .truncate { flex: 1; }
.select-ic { color: var(--text-2); flex: none; }
.select:focus-visible { outline: none; border-color: var(--border-focus); box-shadow: 0 0 0 3px var(--accent-soft); }
/* Options : lignes fines, texte à gauche, interrupteur à droite. */
.opts { border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); overflow: hidden; }
.opt { display: flex; gap: 16px; align-items: center; justify-content: space-between; padding: 10px 16px; cursor: pointer; }
.opt + .opt { border-top: 1px solid var(--border); }
.opt-title { display: block; font-weight: 500; }
.opt-hint { display: block; color: var(--text-2); font-size: var(--fs-sm); margin-top: 2px; line-height: 1.45; }
.actions { display: flex; justify-content: flex-end; }
.tpl { padding-top: 16px; border-top: 1px solid var(--border); }
.kw-field { margin: 4px 0 0 -4px; }
/* Étiquettes : une ligne fine par étiquette, pastille de couleur, nom modifiable sur place. */
.lbl-list { border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); overflow: hidden; }
.lbl { display: flex; align-items: center; gap: 10px; min-height: 42px; padding: 0 8px 0 16px; }
.lbl + .lbl, .lbl-empty + .lbl, .lbl + .lbl-empty { border-top: 1px solid var(--border); }
.lbl-name {
  flex: 1; height: 30px; padding: 0 8px; border-radius: var(--r-sm); border: 1px solid transparent; background: transparent; color: var(--text); font: inherit; outline: none;
}
.lbl-name::placeholder { color: var(--text-3); }
.lbl-name:hover { border-color: var(--border); }
.lbl-name:focus { border-color: var(--border-focus); background: var(--bg-input); box-shadow: 0 0 0 3px var(--accent-soft); }
.lbl.new { background: var(--bg-panel); border-top: 1px solid var(--border); }
.lbl-empty { margin: 0; padding: 12px 16px; color: var(--text-2); font-size: var(--fs-md); }
.swatch { width: 16px; height: 16px; border-radius: 50%; flex: none; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--text) 18%, transparent); }
.swatch:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 2px; }
.swatch.lg { width: 24px; height: 24px; }
.swatch.on { box-shadow: 0 0 0 2px var(--bg-elevated), 0 0 0 4px var(--text-2); }
.palette { display: grid; grid-template-columns: repeat(5, 1fr); gap: 10px; padding: 12px; }
</style>
