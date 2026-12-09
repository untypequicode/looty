/**
 * Syntaxe des formules dans le texte d'une diapositive (#554), partagée par la saisie, le collage et les tests.
 * `$…$` n'est une formule que si le contenu ne commence ni ne finit par une espace (« coûte 5 $ et 6 $ » reste
 * du texte) ; un `$` précédé d'une barre oblique inverse (`\$`) reste un simple signe dollar.
 */

/** Frappe : le `$` fermant vient d'être tapé (il n'est pas encore dans le document). */
export const INLINE_TYPED = /(?:^|[^$\\])\$([^$\s](?:[^$]*[^$\s])?)\$$/
/** Collage : une formule en ligne dans un texte (pas de chiffre juste après le `$` fermant). */
export const INLINE_PASTED = /(?<![$\\])\$([^$\s\n](?:[^$\n]*[^$\s\n])?)\$(?![$\d])/g
/** Frappe : `$$…$$` seul sur sa ligne. */
export const BLOCK_TYPED = /^\$\$([^$]*[^$\s])\$\$$/
