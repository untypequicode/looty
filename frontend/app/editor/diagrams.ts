import type { DiagramStyle } from './diagramStyles'
import { renderMermaid } from './mermaid'

/** Langage d'un bloc Diagramme. Sans attribut `engine`, un bloc est en Mermaid (tous ceux d'avant D2). */
export type DiagramEngine = 'mermaid' | 'd2'
export const diagramEngine = (v: string | null | undefined): DiagramEngine => (v === 'd2' ? 'd2' : 'mermaid')

export async function renderDiagram(engine: DiagramEngine, id: string, code: string, dark: boolean, style: DiagramStyle): Promise<{ svg: string; blocked?: boolean }> {
  if (engine === 'd2') return (await import('./d2')).renderD2(id, code, dark, style)
  return renderMermaid(id, code, dark, style)
}
