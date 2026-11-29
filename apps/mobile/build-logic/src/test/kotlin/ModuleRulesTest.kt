import kotlin.test.Test
import kotlin.test.assertEquals

class ModuleRulesTest {
    @Test
    fun allowedDependenciesPass() {
        val edges = mapOf(
            ":core:model" to emptySet(),
            ":core:data" to setOf(":core:model", ":core:network"),
            ":feature:issues" to setOf(":core:data", ":core:designsystem"),
            ":shared" to setOf(":feature:issues", ":core:network")
        )
        assertEquals(emptyList(), ModuleRules.violations(edges))
    }

    @Test
    fun aFeatureMayNotUseAnotherFeatureOrTheTransport() {
        val edges = mapOf(":feature:issues" to setOf(":feature:auth", ":core:network"))
        assertEquals(
            listOf(
                ":feature:issues must not depend on :core:network",
                ":feature:issues must not depend on :feature:auth"
            ),
            ModuleRules.violations(edges)
        )
    }

    @Test
    fun dependenciesPointInwards() {
        val edges = mapOf(":core:model" to setOf(":core:data"), ":core:network" to setOf(":core:data"))
        assertEquals(2, ModuleRules.violations(edges).size)
    }

    @Test
    fun aNewModuleNeedsARule() {
        val edges = mapOf(":tools" to setOf(":core:model"))
        assertEquals(listOf(":tools has no rule: add it to ModuleRules"), ModuleRules.violations(edges))
    }
}
