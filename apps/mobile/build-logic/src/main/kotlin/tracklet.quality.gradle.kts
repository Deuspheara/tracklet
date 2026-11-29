// Formatting and static analysis of every Kotlin file, run by the tools' own programs so that no
// plugin ties them to a Kotlin or Gradle version.
import org.gradle.api.attributes.Bundling
import org.gradle.api.attributes.Category
import org.gradle.api.attributes.Usage
import org.gradle.api.attributes.java.TargetJvmEnvironment

val libs = the<VersionCatalogsExtension>().named("libs")

fun tool(name: String): Configuration {
    val configuration = configurations.create(name) {
        // Their programs ask for the dependencies one by one, not for a single jar.
        attributes.attribute(Bundling.BUNDLING_ATTRIBUTE, objects.named(Bundling::class.java, Bundling.EXTERNAL))
        attributes.attribute(Usage.USAGE_ATTRIBUTE, objects.named(Usage::class.java, Usage.JAVA_RUNTIME))
        attributes.attribute(Category.CATEGORY_ATTRIBUTE, objects.named(Category::class.java, Category.LIBRARY))
        // The standard library also exists as shared metadata, which a program cannot run.
        attributes.attribute(
            TargetJvmEnvironment.TARGET_JVM_ENVIRONMENT_ATTRIBUTE,
            objects.named(TargetJvmEnvironment::class.java, TargetJvmEnvironment.STANDARD_JVM)
        )
        attributes.attribute(Attribute.of("org.jetbrains.kotlin.platform.type", String::class.java), "jvm")
    }
    dependencies.add(name, libs.findLibrary(name).get())
    return configuration
}

val ktlintTool = tool("ktlint")
val detektTool = tool("detekt")

fun ktlint(name: String, what: String, vararg options: String) = tasks.register<JavaExec>(name) {
    group = "verification"
    description = what
    classpath = ktlintTool
    mainClass = "com.pinterest.ktlint.Main"
    workingDir = rootDir
    args(*options, "**/src/**/*.kt", "**/*.kts", "!**/build/**", "!**/generated/**")
}

ktlint("ktlintCheck", "Fails on Kotlin that is not formatted.")
ktlint("ktlintFormat", "Formats the Kotlin files.", "--format")

tasks.register<JavaExec>("detekt") {
    group = "verification"
    description = "Static analysis of the Kotlin files."
    classpath = detektTool
    mainClass = "io.gitlab.arturbosch.detekt.cli.Main"
    workingDir = rootDir
    args(
        "--input", rootDir.path,
        "--includes", "**/src/**/*.kt",
        "--excludes", "**/build/**,**/generated/**",
        "--config", "${rootDir.path}/config/detekt.yml",
        "--build-upon-default-config",
        "--parallel"
    )
}
