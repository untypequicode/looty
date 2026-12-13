import { defineCollection, z } from 'astro:content'
import { docsLoader } from '@astrojs/starlight/loaders'
import { docsSchema } from '@astrojs/starlight/schema'

// `seoTitle` : balise <title> complète de la page (moteurs de recherche, onglets), plus précise que le titre affiché ;
// sans elle, « <titre> · Looty docs » (src/routeData.ts).
export const collections = { docs: defineCollection({ loader: docsLoader(), schema: docsSchema({ extend: z.object({ seoTitle: z.string().max(70).optional() }) }) }) }
