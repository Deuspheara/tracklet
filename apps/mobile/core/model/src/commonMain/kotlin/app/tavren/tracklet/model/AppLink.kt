package app.tavren.tracklet.model

/**
 * An address the app opens: what the server mails (`https://server/auth/app#…`, `…/open#ENG-12`),
 * the browser app's address of an issue or a project (`…/app/<workspace>/issue/ENG-12`,
 * `…/app/<workspace>/project/<id>`) and the app's own scheme (`tracklet://auth/…`,
 * `tracklet://issue/ENG-12`, `tracklet://project/<id>`).
 */
sealed interface AppLink {
    /**
     * A mailed sign-in. `origin` is the server an `https` address came from, and null behind the
     * app's scheme, which names none: a link never chooses the server by itself.
     */
    data class SignIn(val token: String, val code: String?, val origin: String?) : AppLink

    /**
     * Something with a page. `workspace` is the one a browser address names, as addresses name
     * it; other links name none.
     */
    sealed interface Page : AppLink {
        val workspace: String?
    }

    /** An issue named as people write it, such as `ENG-12`. */
    data class Issue(val identifier: String, override val workspace: String? = null) : Page

    data class Project(val id: String, override val workspace: String? = null) : Page

    companion object {
        private val token = Regex("ml_[A-Za-z0-9_-]{1,200}")
        private val code = Regex("[0-9]{6}")
        private val identifier = Regex("[A-Z0-9]{2,10}-[0-9]{1,9}")
        private val projectId = Regex("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")
        private val browsed =
            Regex("(?:.*/)?app/([a-z0-9-]{1,64})/(issue|project)/([^/]+)(?:/overview)?")

        /** What `address` asks for, or null when it is not one the app knows. */
        fun parse(address: String): AppLink? {
            val scheme = address.substringBefore("://", "").lowercase()
            val rest = address.substringAfter("://", "")
            return when (scheme) {
                "tracklet" -> ownScheme(rest)
                "https", "http" -> web(scheme, rest)
                else -> null
            }
        }

        private fun ownScheme(rest: String): AppLink? {
            val kind = rest.substringBefore('/')
            val value = rest.substringAfter('/', "")
            return when (kind) {
                "auth" -> signIn(value.substringBefore('?'), parameter(value.substringAfter('?', "")), null)
                "issue" -> issue(value)
                "project" -> project(value)
                else -> null
            }
        }

        private fun web(scheme: String, rest: String): AppLink? {
            val fragment = rest.substringAfter('#', "")
            val address = rest.substringBefore('#').substringBefore('?')
            val host = address.substringBefore('/')
            if (host.isEmpty()) return null
            val path = address.substringAfter('/', "").trimEnd('/')
            // A server published under a prefix keeps these endings.
            return when {
                path == "auth/app" || path.endsWith("/auth/app") -> signIn(
                    fragment.substringBefore('&'),
                    parameter(fragment.substringAfter('&', "")),
                    "$scheme://${host.lowercase()}"
                )

                path == "open" || path.endsWith("/open") -> issue(fragment)

                else -> browsed.matchEntire(path)?.destructured?.let { (workspace, kind, name) ->
                    if (kind == "issue") issue(name, workspace) else project(name, workspace)
                }
            }
        }

        private fun parameter(query: String): String? =
            query.split('&').firstOrNull { it.startsWith("code=") }?.removePrefix("code=")

        private fun signIn(secret: String, digits: String?, origin: String?): AppLink? =
            if (token.matches(secret)) SignIn(secret, digits?.takeIf(code::matches), origin) else null

        private fun issue(name: String, workspace: String? = null): AppLink? =
            if (identifier.matches(name)) Issue(name, workspace) else null

        private fun project(id: String, workspace: String? = null): AppLink? =
            if (projectId.matches(id)) Project(id, workspace) else null
    }
}
