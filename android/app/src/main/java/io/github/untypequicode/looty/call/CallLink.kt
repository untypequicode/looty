package io.github.untypequicode.looty.call

import java.net.URLEncoder

/** Une salle d'appel (page, projet ou espace), sans accès à Android : testable sur la JVM. */
data class CallLink(val ws: String, val kind: String, val id: String, val title: String) {
    val valid: Boolean get() = UUID.matches(ws) && kind in KINDS && UUID.matches(id)

    /** Page web qui ne contient que l'appel (frontend/app/pages/w/[ws]/call). */
    val path: String get() = "/w/$ws/call/$kind/$id"
    val pathWithTitle: String get() = "$path?title=${URLEncoder.encode(title.take(200), "UTF-8").replace("+", "%20")}"
    val peoplePath: String get() = "/api/calls/$kind/$id/people"

    fun sameRoom(o: CallLink?) = o != null && kind == o.kind && id == o.id

    companion object {
        val KINDS = setOf("page", "project", "workspace")
        private val UUID = Regex("[0-9a-fA-F]{8}(-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}")

        /** L'écran d'appel n'affiche que sa page : tout autre chemin (connexion, espace…) s'ouvre ailleurs. */
        fun isCallPath(path: String?): Boolean = path != null && Regex("/w/[^/]+/call/[^/]+/[^/]+/?").matches(path)
    }
}
