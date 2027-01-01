import { BookCheck, Download, FileText, Folder, Globe, NotebookText, Presentation, Sigma, Type } from 'lucide-vue-next'
import type { Component } from 'vue'
import type { PortalType } from '~/utils/portalNav'

/** Icône de chaque type d'élément, la même en composition et chez le visiteur. */
export const PORTAL_ICONS: Record<PortalType, Component> = { section: Folder, page: FileText, slides: Presentation, latex: Sigma, typst: Type, notebook: NotebookText, site: Globe, study: BookCheck, file: Download }
