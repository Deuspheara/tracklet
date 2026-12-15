/** Which module may depend on which (ADR 0023 and 0025). Pure, so that it can be tested. */
object ModuleRules {
    private val core =
        listOf(
            ":core:model",
            ":core:network",
            ":core:database",
            ":core:data",
            ":core:presentation",
            ":core:designsystem"
        )

    /** Helpers of tests alone: only test source sets, which these rules leave free, may use it. */
    private const val TESTING = ":core:testing"

    private fun allowed(module: String): ((String) -> Boolean)? = when {
        module == ":core:model" || module == TESTING -> { _ -> false }

        module == ":core:network" || module == ":core:database" || module == ":core:presentation" ->
            { target -> target == ":core:model" }

        module == ":core:designsystem" ->
            { target -> target == ":core:model" || target == ":core:presentation" }

        module == ":core:data" ->
            { target -> target in setOf(":core:model", ":core:network", ":core:database") }

        module.startsWith(":feature:") ->
            { target -> target in setOf(":core:model", ":core:data", ":core:presentation", ":core:designsystem") }

        module == ":shared" -> { target -> target in core || target.startsWith(":feature:") }

        // :baselineprofile gives the app no code, only the profile its journeys record.
        module == ":androidApp" ->
            { target -> target in setOf(":shared", ":core:designsystem", ":baselineprofile") }

        else -> null
    }

    /** The dependencies in `edges` that the rules forbid, one message each. */
    fun violations(edges: Map<String, Set<String>>): List<String> = edges.entries
        .sortedBy { it.key }
        .flatMap { (module, targets) ->
            val rule = allowed(module)
            when {
                rule == null && targets.isNotEmpty() -> listOf("$module has no rule: add it to ModuleRules")

                rule == null -> emptyList()

                else -> targets.filter { it != module && !rule(it) }.sorted()
                    .map { "$module must not depend on $it" }
            }
        }
}
