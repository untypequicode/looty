<script setup lang="ts">
import { Copy } from 'lucide-vue-next'
import { useI18n, currentLocale } from '~/composables/useI18n'
import { MCP_TOOLS, mcpConfig, type McpTool } from '~/composables/useMcp'
import { toast } from '~/composables/useToast'

/** Adresse et configuration à copier, outil par outil. `token` : la clé qui vient d'être créée, sinon un repère. */
const props = defineProps<{ token?: string }>()
const { t } = useI18n()
const NAMES: Record<Exclude<McpTool, 'other'>, string> = { claude: 'Claude', claudeCode: 'Claude Code', vscode: 'VS Code', codex: 'Codex', gemini: 'Gemini CLI' }
const tool = ref<McpTool>('claude')
const url = computed(() => `${window.location.origin}/api/mcp`)
const config = computed(() => mcpConfig(tool.value, url.value, props.token ?? t('mcp.keyPlaceholder')))
const docs = computed(() => `https://looty.untypequicode.fr${currentLocale() === 'fr' ? '/fr' : ''}/docs/use/features/ai-tools/`)
async function copy(text: string) {
  await navigator.clipboard.writeText(text)
  toast.success(t('common.copied'))
}
</script>

<template>
  <div class="mc">
    <div class="mc-tools" role="radiogroup" :aria-label="t('mcp.tool')">
      <button v-for="k in MCP_TOOLS" :key="k" type="button" role="radio" class="mc-tool" :class="{ on: tool === k }" :aria-checked="tool === k" @click="tool = k">{{ k === 'other' ? t('mcp.other') : NAMES[k] }}</button>
    </div>
    <p class="mc-step">{{ t(`mcp.steps.${tool}`) }}</p>
    <div class="mc-field">
      <span class="mc-label">{{ t('mcp.address') }}</span>
      <code class="mc-code">{{ url }}</code>
      <UiButton size="sm" variant="ghost" :icon="Copy" :aria-label="`${t('mcp.copyConfig')} · ${t('mcp.address')}`" @click="copy(url)" />
    </div>
    <div v-if="token && (tool === 'vscode' || tool === 'claude')" class="mc-field">
      <span class="mc-label">{{ t('mcp.key') }}</span>
      <code class="mc-code">{{ token }}</code>
      <UiButton size="sm" variant="ghost" :icon="Copy" :aria-label="`${t('mcp.copyConfig')} · ${t('mcp.key')}`" @click="copy(token)" />
    </div>
    <div class="mc-config">
      <pre class="mc-pre" tabindex="0"><code data-testid="mcp-config">{{ config }}</code></pre>
      <UiButton size="sm" :icon="Copy" @click="copy(config)">{{ t('mcp.copyConfig') }}</UiButton>
    </div>
    <p v-if="tool === 'claude'" class="mc-warn">{{ t('mcp.steps.claudeTeam') }}</p>
    <a class="mc-docs" :href="docs" target="_blank" rel="noopener">{{ t('mcp.docs') }}</a>
  </div>
</template>

<style scoped>
.mc { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
.mc-tools { display: flex; flex-wrap: wrap; gap: 6px; }
.mc-tool { height: 30px; padding: 0 12px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); background: var(--bg-elevated); color: var(--text-2); font-size: var(--fs-sm); font-weight: 500; transition: background var(--dur-fast) var(--ease), color var(--dur-fast) var(--ease); }
.mc-tool:hover { color: var(--text); background: var(--bg-hover); }
.mc-tool.on { border-color: var(--accent); background: var(--accent-soft); color: var(--text); }
.mc-tool:focus-visible { outline: none; box-shadow: 0 0 0 3px var(--accent-soft); border-color: var(--border-focus); }
.mc-step { margin: 0; max-width: 68ch; color: var(--text); font-size: var(--fs-md); line-height: 1.5; }
.mc-field { display: flex; align-items: center; gap: 10px; min-width: 0; padding: 4px 4px 4px 12px; border-radius: var(--r-sm); background: var(--bg-code); }
.mc-label { flex: none; color: var(--text-2); font-size: var(--fs-sm); }
.mc-code { flex: 1; min-width: 0; font-family: var(--font-mono); font-size: var(--fs-sm); overflow-wrap: anywhere; }
.mc-config { display: flex; flex-direction: column; align-items: flex-start; gap: 8px; min-width: 0; }
.mc-pre { width: 100%; margin: 0; padding: 12px; border-radius: var(--r-sm); background: var(--bg-code); color: var(--text); font-family: var(--font-mono); font-size: var(--fs-sm); line-height: 1.55; white-space: pre-wrap; overflow-wrap: anywhere; }
.mc-pre:focus-visible { outline: none; box-shadow: 0 0 0 3px var(--accent-soft); }
.mc-warn { margin: 0; padding: 10px 12px; max-width: 68ch; border: 1px solid color-mix(in srgb, var(--orange) 50%, var(--border)); border-radius: var(--r-sm); color: var(--text); font-size: var(--fs-sm); line-height: 1.5; }
.mc-docs { align-self: flex-start; color: var(--accent-text); font-size: var(--fs-sm); text-decoration: underline; text-underline-offset: 2px; }
@media (max-width: 639px) { .mc-tool { height: 40px; } }
</style>
