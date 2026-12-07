// Les dix thèmes de Looty : noms, descriptions, signature et mouvement (en toutes lettres), polices.
// Les couleurs ne sont pas ici : elles viennent des feuilles de l'application (voir themeCss.ts).
import type { ThemeId } from './themeCss'
import type { Lang } from './i18n'

interface Text { line: string; signature: string; motion: string }
interface Info { name: { en: string; fr: string }; fonts: string[]; en: Text; fr: Text }

export const THEME_INFO: Record<ThemeId, Info> = {
  nocturne: {
    name: { en: 'Nocturne', fr: 'Nocturne' }, fonts: ['Inter', 'JetBrains Mono'],
    en: { line: 'The default look: a dark reference, dense Inter, status icons and priority bars.', signature: 'Status icons: a circle that fills a little more at each step, from dotted to checked.', motion: 'The tick box fills from its centre when you finish a task.' },
    fr: { line: 'L’interface par défaut : le sombre de référence, Inter dense, icônes de statut et barres de priorité.', signature: 'Les icônes de statut : un cercle qui se remplit à chaque étape, du pointillé à la coche.', motion: 'La case se remplit depuis son centre quand vous terminez une tâche.' },
  },
  sumi: {
    name: { en: 'Sumi', fr: 'Sumi' }, fonts: ['Zen Old Mincho', 'Zen Kaku Gothic New', 'DM Mono'],
    en: { line: 'The paper diary kept day by day: light paper, sumi ink, a single vermilion.', signature: 'A date block on every task, and the round seals of per-person validation.', motion: 'The seal is pressed onto the page when something is validated.' },
    fr: { line: 'L’agenda papier tenu au jour le jour : papier clair, encre sumi, une seule couleur vermillon.', signature: 'Le bloc date sur chaque tâche, et les sceaux ronds de la validation par personne.', motion: 'Le sceau s’appose sur la page quand on valide.' },
  },
  grille: {
    name: { en: 'Grid', fr: 'Grille' }, fonts: ['Geist', 'Geist Mono'],
    en: { line: 'Black, white, a strict grid and one signal colour for each workspace.', signature: 'A top band in the workspace colour and big column counters under a heavy rule.', motion: 'When a column count changes, the digit slides out and the new one slides in.' },
    fr: { line: 'Noir, blanc, une grille stricte et une couleur signal propre à chaque espace.', signature: 'La bande du haut à la couleur de l’espace et les grands compteurs de colonnes sous un filet.', motion: 'Quand le compteur d’une colonne change, le chiffre glisse et le nouveau apparaît.' },
  },
  metro: {
    name: { en: 'Metro', fr: 'Métro' }, fonts: ['Overpass', 'Overpass Mono'],
    en: { line: 'Every board is a coloured line, every milestone a station.', signature: 'The list view reads like stations along a vertical line, with line roundels on the active item.', motion: 'A station fills with colour when its task is done.' },
    fr: { line: 'Chaque tableau est une ligne de couleur, chaque jalon une station.', signature: 'La vue liste se lit comme des stations sur une ligne verticale, avec la pastille de ligne sur l’élément actif.', motion: 'Une station se remplit de couleur quand sa tâche est faite.' },
  },
  cocon: {
    name: { en: 'Cocoon', fr: 'Cocon' }, fonts: ['Figtree', 'JetBrains Mono'],
    en: { line: 'Soft and welcoming: colour is only used for what you can touch.', signature: 'One vivid colour, kept for actions, and a white pill for the active item in the navigation.', motion: 'Buttons and tick boxes sink under your finger, then come back with a slight bounce.' },
    fr: { line: 'Doux et accueillant : la couleur ne sert qu’à ce que l’on peut toucher.', signature: 'Une seule couleur vive, réservée aux actions, et une pastille blanche pour l’élément actif de la navigation.', motion: 'Boutons et cases s’enfoncent sous le doigt, puis reviennent avec un léger rebond.' },
  },
  riso: {
    name: { en: 'Riso', fr: 'Riso' }, fonts: ['Bricolage Grotesque', 'Schibsted Grotesk', 'JetBrains Mono'],
    en: { line: 'Layers of flat ink, like a poster printed on a risograph.', signature: 'A yellow plate printed slightly off-register on the selection and on near deadlines.', motion: 'The yellow plate slides into register when you select a card.' },
    fr: { line: 'Des aplats d’encre qui se superposent, comme une affiche imprimée en risographie.', signature: 'La plaque jaune légèrement décalée sur la sélection et les échéances proches.', motion: 'La plaque jaune glisse jusqu’au repérage quand on sélectionne une carte.' },
  },
  surligneur: {
    name: { en: 'Highlighter', fr: 'Surligneur' }, fonts: ['Newsreader', 'IBM Plex Sans', 'IBM Plex Mono'],
    en: { line: 'Black ink, a reading serif and four highlighters to show status.', signature: 'The highlighter stroke behind the text, and italic serif headings.', motion: 'The highlighter stroke is drawn from left to right as it appears.' },
    fr: { line: 'Encre noire, serif de lecture, et quatre surligneurs pour dire l’état.', signature: 'Le trait de surligneur derrière le texte, et des titres en italique serif.', motion: 'Le trait de surligneur se dessine de gauche à droite à son apparition.' },
  },
  departs: {
    name: { en: 'Departures', fr: 'Départs' }, fonts: ['Big Shoulders Display', 'Archivo', 'JetBrains Mono'],
    en: { line: 'Deadlines laid out like a station departures board, in split-flap cells.', signature: 'Condensed capitals, and dates shown as flap cells with a middle line.', motion: 'Dates flip like a split-flap board when they appear or change.' },
    fr: { line: 'Les échéances rangées comme des départs, dans des cases à palettes.', signature: 'Des capitales condensées, et des dates en palettes à ligne médiane.', motion: 'Les dates basculent comme sur un tableau à palettes, à leur apparition ou à leur changement.' },
  },
  tampon: {
    name: { en: 'Stamp', fr: 'Tampon' }, fonts: ['Familjen Grotesk', 'Courier Prime'],
    en: { line: 'Every task is a ticket with a stub; you validate it with a stamp.', signature: 'The perforated stub, and the Validated and Cancelled stamps.', motion: 'The stamp drops onto the ticket when you validate it.' },
    fr: { line: 'Chaque tâche est un coupon à souche ; on valide par un visa.', signature: 'La souche perforée et les tampons Validé ou Annulé.', motion: 'Le tampon tombe sur le coupon quand on valide.' },
  },
  graphite: {
    name: { en: 'Graphite', fr: 'Graphite' }, fonts: ['Inter', 'JetBrains Mono'],
    en: { line: 'The standard of today’s work tools, cleanly executed.', signature: 'No particular gesture: the familiar, without surprises.', motion: 'No special motion: only the short, quiet transitions shared by every theme.' },
    fr: { line: 'Le standard des outils de travail actuels, exécuté proprement.', signature: 'Aucun geste particulier : le familier, sans surprise.', motion: 'Aucun mouvement particulier : seulement les transitions brèves et discrètes communes à tous les thèmes.' },
  },
}

export const themeName = (id: ThemeId, lang: Lang) => THEME_INFO[id].name[lang]
