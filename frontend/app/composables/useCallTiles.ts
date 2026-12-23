import { computed, ref, watch } from 'vue'
import { featured } from '~/utils/callLayout'
import { useI18n } from './useI18n'
import { useAuth } from './useAuth'
import { useWorkspace } from './useWorkspace'
import { callState, peerList } from './useCall'

/** Ce qu'affichent la vue d'appel et la vignette : une tuile par personne, plus une par écran partagé. */
export interface CallTile {
  /** « p:<participant> » ou « s:<participant> » (écran). */
  key: string
  id: string
  kind: 'person' | 'share'
  name: string
  /** Nom réel, pour les initiales de l'avatar (« Vous » n'en a pas). */
  initials: string
  avatar?: string | null
  stream: MediaStream | null
  self: boolean
  muted: boolean
  speaking: boolean
  status: string
}

/** La seule tuile montrée quand la place manque (vignette, image dans l'image d'Android). */
export function useFeaturedTile() {
  const { people, shares } = useCallTiles()
  // Dernière personne qui a parlé (hors soi), gardée au moins 1,5 s pour que la vignette ne saute pas.
  const speaker = ref('')
  let since = 0
  watch(() => peerList.value.find((p) => p.speaking)?.id, (id) => {
    if (!id || id === speaker.value || Date.now() - since < 1500) return
    speaker.value = id
    since = Date.now()
  }, { immediate: true })
  return computed(() => {
    const id = featured(peerList.value.map((p) => ({ id: p.id, speaking: p.speaking, cam: !!p.camStream, share: !!p.shareStream })), speaker.value)
    return shares.value.find((x) => x.id === id) ?? people.value.find((x) => x.id === id) ?? people.value[people.value.length - 1]!
  })
}

export function useCallTiles() {
  const { t } = useI18n()
  const { user } = useAuth()
  const { member } = useWorkspace()
  const statusOf = (p: { state: string; reconnecting: boolean }) =>
    p.reconnecting ? t('calls.reconnecting') : p.state === 'connected' ? '' : p.state === 'failed' ? t('calls.failed') : t('calls.connecting')

  const people = computed<CallTile[]>(() => [
    ...peerList.value.map((p): CallTile => ({
      key: `p:${p.id}`, id: p.id, kind: 'person', name: p.name || t('calls.unknown'), initials: p.name, avatar: member(p.user)?.avatar_url,
      stream: p.camStream, self: false, muted: p.muted, speaking: p.speaking, status: statusOf(p),
    })),
    { key: 'p:_me', id: '_me', kind: 'person', name: t('calls.you'), initials: user.value?.name ?? '', avatar: user.value?.avatar_url, stream: callState.localCam, self: true, muted: callState.muted, speaking: callState.selfSpeaking, status: '' },
  ])
  const shares = computed<CallTile[]>(() => peerList.value.filter((p) => p.shareStream).map((p): CallTile => ({
    key: `s:${p.id}`, id: p.id, kind: 'share', name: p.name || t('calls.unknown'), initials: p.name, stream: p.shareStream, self: false, muted: false, speaking: false, status: '',
  })))
  return { people, shares }
}
