<script setup lang="ts">
import { FileText, Sigma, Type, Globe, NotebookText, PenTool, LockKeyhole, BookCheck, LayoutTemplate, PanelsTopLeft, Presentation } from 'lucide-vue-next'
import { useTemplates } from '~/composables/useTemplates'
import type { Placement } from '@floating-ui/vue'
import type { MenuItem } from '~/components/ui/Menu.vue'
import { usePages, type NewPageProject } from '~/composables/usePages'
import { useI18n } from '~/composables/useI18n'
import { openStudyCreate } from '~/composables/useStudyCreate'
import { useWorkspaceId, useWorkspace, links } from '~/composables/useWorkspace'

/**
 * « Nouveau » des documents : une page, une page qui porte un projet (LaTeX, site,
 * notebook) et s'ouvre sur ses fichiers et son aperçu, ou un entraînement.
 */
/** `parentId` : le choix crée sous cette page, sans document personnel (qui n'a pas de sens sous une page). */
/** `personalOnly` : rôle en lecture seule, qui ne peut créer que des documents personnels. */
const props = withDefaults(defineProps<{ parentId?: string | null; placement?: Placement; personalOnly?: boolean }>(), { parentId: null, placement: 'bottom-end', personalOnly: false })
const emit = defineEmits<{ (e: 'created', id: string): void }>()
const { t } = useI18n()
const { createAndOpen, createPage } = usePages()
// Ouvrable de l'extérieur (« Ajouter un sous-document » du menu « … » d'une page).
const open = defineModel<boolean>('open', { default: false })
const wsId = useWorkspaceId()
const { workspace } = useWorkspace()
// Dans l'espace perso, tout est déjà privé.
const personalSpace = computed(() => !!workspace.data.value?.personal)
// Modèles de document : proposés quand il y en a (ceux de l'espace et les modèles fournis).
defineOptions({ inheritAttrs: false })
const tplOpen = ref(false)
const { data: allTemplates } = useTemplates(wsId, () => !props.personalOnly)
const pageTemplates = computed(() => (allTemplates.value ?? []).filter((x) => x.kind === 'page'))
async function fromTemplate(id: string) {
  tplOpen.value = false
  const p = await createPage({ parentId: props.parentId, templateId: id })
  await navigateTo(links.doc(wsId.value, p.id))
  emit('created', p.id)
}

async function create(project?: NewPageProject, personal = false) {
  const p = await createAndOpen(props.parentId, project, personal)
  emit('created', p.id)
}
async function createCanvas() {
  const p = await createPage({ parentId: props.parentId, title: t('canvas.untitled'), defaultView: 'canvas' })
  await navigateTo(links.doc(wsId.value, p.id))
  emit('created', p.id)
}
async function createPortal() {
  const p = await createPage({ parentId: props.parentId, title: t('portal.newTitle'), defaultView: 'portal' })
  await navigateTo(links.doc(wsId.value, p.id))
  emit('created', p.id)
}
// Présentation : vide, d'un modèle fourni ou d'un modèle de l'espace (#532, #533).
const deckOpen = ref(false)
function createSlides() { deckOpen.value = true }
const items = computed<MenuItem[]>(() => props.personalOnly
  ? [
      { label: t('personalItem.newPersonalDoc'), icon: LockKeyhole, onSelect: () => create(undefined, true) },
      { label: t('study.new'), icon: BookCheck, onSelect: () => openStudyCreate(wsId.value, { parentId: props.parentId, personal: true }) },
    ]
  : [
  { label: t('projects.pageKinds.doc'), icon: FileText, onSelect: () => create() },
  { label: t('canvas.title'), icon: PenTool, onSelect: createCanvas },
  { label: t('slides.newPresentation'), icon: Presentation, onSelect: createSlides },
  ...(pageTemplates.value.length ? [{ label: t('tpl.fromTemplate'), icon: LayoutTemplate, onSelect: () => (tplOpen.value = true) }] : []),
  // Document visible de soi seul, rangé ici (ex. son TP sous la page du cours).
  ...(personalSpace.value || props.parentId ? [] : [{ label: t('personalItem.newPersonalDoc'), icon: LockKeyhole, onSelect: () => create(undefined, true) }]),
  // Entraînement (QCM, questionnaire, fiches, synthèse) : un élément de l'arbre comme une page.
  { label: t('study.new'), icon: BookCheck, onSelect: () => openStudyCreate(wsId.value, { parentId: props.parentId }) },
  // Portail : un mini-site à partager, composé de pages et de documents de l'espace (ADR 0028).
  { label: t('portal.new'), icon: PanelsTopLeft, onSelect: createPortal },
  { divider: true },
  { heading: t('projects.pageKinds.projects') },
  { label: t('projects.pageKinds.latex'), icon: Sigma, onSelect: () => create({ kind: 'latex', template: 'article' }) },
  { label: t('projects.pageKinds.typst'), icon: Type, onSelect: () => create({ kind: 'typst', template: 'article' }) },
  { label: t('projects.pageKinds.site'), icon: Globe, onSelect: () => create({ kind: 'site', template: 'starter' }) },
  { label: t('projects.pageKinds.notebook'), icon: NotebookText, onSelect: () => create({ kind: 'notebook', template: 'starter' }) },
])
</script>

<template>
  <UiMenu v-bind="$attrs" v-model:open="open" :items="items" :placement="placement" :width="230">
    <slot :open="open" />
  </UiMenu>
  <SlidesNewDeckDialog v-model:open="deckOpen" :parent-id="parentId" @created="(id: string) => emit('created', id)" />
  <UiDialog v-model:open="tplOpen" :title="t('tpl.pick')" :width="460">
    <div class="tpl-pick">
      <button v-for="x in pageTemplates" :key="x.id" type="button" class="tpl-row" @click="fromTemplate(x.id)">
        <LayoutTemplate :size="16" />
        <span>{{ x.name }}</span>
        <span v-if="x.builtin" class="faint tpl-tag">{{ t('tpl.builtin') }}</span>
      </button>
    </div>
  </UiDialog>
</template>

<style scoped>
/* Modèles : rangées à filet dans une carte calme. */
.tpl-pick { display: flex; flex-direction: column; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); overflow: hidden; max-height: 60vh; overflow-y: auto; }
.tpl-row { display: flex; align-items: center; gap: 10px; padding: 10px 16px; text-align: left; color: var(--text); font-size: var(--fs-md); transition: background var(--dur-fast); }
.tpl-row + .tpl-row { border-top: 1px solid var(--border); }
.tpl-row > svg { color: var(--text-2); flex: none; }
.tpl-row:hover { background: var(--bg-hover); }
.tpl-row:focus-visible { outline: none; box-shadow: inset 0 0 0 2px var(--border-focus); }
.tpl-tag { margin-left: auto; font-size: var(--fs-sm); color: var(--text-2); }
</style>
