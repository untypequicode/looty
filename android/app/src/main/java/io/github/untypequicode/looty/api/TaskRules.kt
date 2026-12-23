package io.github.untypequicode.looty.api

/** Règles de validation des tâches, les mêmes que sur le web (frontend/app/utils/taskState.ts) et le serveur. */

/** J'ai validé ma part (« je ne ferai pas » n'est pas une validation). */
fun Task.validatedBy(me: String?): Boolean = me != null && me in validations && me !in wont_do

/** Terminée pour moi : pour toute l'équipe, ou dès que j'ai validé ma part. */
fun Task.doneFor(me: String?): Boolean = is_completed || validatedBy(me)

/** Le bouton n'agit que sur ma part : tâche « par personne », ou parente dont j'ai fini les sous-tâches quand d'autres sont attendus. */
fun Task.togglesOnlyMine(subtasks: List<Task>, me: String): Boolean {
    if (is_per_person) return true
    if (is_completed) return false
    if (validatedBy(me)) return true
    val open = subtasks.filter { !it.is_completed }
    val left = open.any { me !in it.validations && (!it.is_per_person || it.assignees.isEmpty() || me in it.assignees) }
    return !left && open.any { me in it.validations }
}

/** État affiché tout de suite après un appui, avant la réponse du serveur. */
fun Task.toggled(subtasks: List<Task>, me: String): Task =
    if (togglesOnlyMine(subtasks, me)) copy(validations = if (validatedBy(me)) validations - me else (validations - me) + me, wont_do = wont_do - me)
    else copy(is_completed = !is_completed)
