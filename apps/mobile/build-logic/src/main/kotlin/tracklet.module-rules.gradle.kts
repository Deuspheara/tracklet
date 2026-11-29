// `./gradlew checkModuleRules` fails when a module declares a dependency ADR 0023 does not allow.
import org.gradle.api.artifacts.ProjectDependency

val checkModuleRules = tasks.register("checkModuleRules") {
    group = "verification"
    description = "Fails on a dependency between modules that the architecture does not allow."
}

gradle.projectsEvaluated {
    // Collected once every module has declared its dependencies, as plain text for the task.
    val edges: Map<String, Set<String>> = subprojects.associate { module ->
        module.path to module.configurations
            .filterNot { it.name.contains("test", ignoreCase = true) }
            .flatMap { it.dependencies.withType(ProjectDependency::class.java) }
            .map { it.path }
            .toSet()
    }
    checkModuleRules.configure {
        val found = ModuleRules.violations(edges)
        doLast {
            if (found.isNotEmpty()) throw GradleException(found.joinToString("\n", "Module rules broken:\n"))
        }
    }
}
