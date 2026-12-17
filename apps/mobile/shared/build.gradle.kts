import co.touchlab.skie.configuration.FlowInterop
import co.touchlab.skie.configuration.SealedInterop
import java.io.OutputStream
import java.security.DigestInputStream
import java.security.MessageDigest
import org.jetbrains.kotlin.gradle.plugin.mpp.KotlinNativeTarget
import org.jetbrains.kotlin.gradle.plugin.mpp.TestExecutable
import org.jetbrains.kotlin.gradle.targets.native.tasks.KotlinNativeSimulatorTest

plugins {
    id("tracklet.kmp.library")
    id("tracklet.screenshots")
    id("tracklet.licences")
    alias(libs.plugins.kotlin.serialization)
    alias(libs.plugins.skie)
}

// What Swift is given: the types and view models its screens are made from.
val exported = listOf(
    ":core:model",
    ":core:presentation",
    ":core:data",
    ":feature:auth",
    ":feature:issues",
    ":feature:compose",
    ":feature:inbox",
    ":feature:search",
    ":feature:browse",
    ":feature:settings"
)

// The table of cases every crash filter runs (docs/sentry.md), handed to the tests as Kotlin so
// that the iOS simulator's tests read it as the JVM's do, without a file.
val scrubCasesFile = rootProject.layout.projectDirectory.file("../../crates/telemetry/tests/scrub_cases.json")
val scrubCases = tasks.register("scrubCases") {
    val source = scrubCasesFile.asFile
    val output = layout.buildDirectory.dir("generated/scrubCases/kotlin")
    inputs.file(source)
    outputs.dir(output)
    doLast {
        val text = source.readText()
        check("\"\"\"" !in text) { "scrub_cases.json holds three double quotes in a row" }
        val parts = text.chunked(8_000).joinToString(",\n") { "    \"\"\"" + it.replace("$", "\${'$'}") + "\"\"\"" }
        val file = output.get().file("app/tavren/tracklet/shared/crash/ScrubCasesJson.kt").asFile
        file.parentFile.mkdirs()
        file.writeText(
            "// Made from crates/telemetry/tests/scrub_cases.json by the scrubCases task: do not edit.\n" +
                "package app.tavren.tracklet.shared.crash\n\n" +
                "internal val SCRUB_CASES_JSON: String = listOf(\n$parts\n).joinToString(\"\")\n"
        )
    }
}

kotlin {
    sourceSets.commonTest { kotlin.srcDir(scrubCases) }
    // Android lint reads the test sources too, but not through the source set's task wiring.
    tasks.matching { it.name.startsWith("lint") || it.name.endsWith("LintModel") }
        .configureEach { dependsOn(scrubCases) }
    targets.withType<KotlinNativeTarget>().configureEach {
        binaries.framework {
            baseName = "Shared"
            isStatic = true
            exported.forEach { export(project(it)) }
            export(libs.lifecycle.viewmodel)
        }
    }

    sourceSets {
        commonMain.dependencies {
            exported.forEach { api(project(it)) }
            api(libs.lifecycle.viewmodel)
            implementation(libs.koin.core)
            implementation(libs.serialization.json)
            implementation(libs.sentry.kmp)
        }
        iosMain.dependencies { implementation(project(":core:database")) }
        commonTest.dependencies {
            implementation(project(":core:database"))
            implementation(libs.coroutines.test)
        }
        getByName("androidHostTest").dependencies {
            implementation(libs.compose.ui.test)
        }
        androidMain.dependencies {
            api(project(":core:designsystem"))
            implementation(libs.coil.compose)
            implementation(libs.koin.compose.viewmodel)
            implementation(libs.lifecycle.viewmodel.compose)
            implementation(libs.lifecycle.runtime.compose)
            implementation(libs.lifecycle.viewmodel.navigation3)
            // The platform shell holds each tab's stack, so these types are part of this module.
            api(libs.navigation3.ui)
            // The frame's width decides between the bar, the rail and the sidebar.
            implementation(libs.compose.material3.adaptive)
            implementation(libs.compose.material3.navigation.suite)
            // A list and an issue side by side, from the same back stack.
            implementation(libs.compose.material3.adaptive.layout)
            implementation(libs.compose.material3.adaptive.navigation3)
        }
    }
}

// Sentry Cocoa for the iOS tests, which are linked here and not by Xcode: the released dynamic
// framework of the version the app takes through SwiftPM (iosApp/project.yml), checked against the
// SHA-256 that sentry-cocoa's Package.swift gives for it. A new version needs its SHA-256 here.
val sentryCocoaVersion = providers.fileContents(
    rootProject.layout.projectDirectory.file("iosApp/project.yml")
).asText.get()
    .substringAfter("  Sentry:\n").substringAfter("exactVersion:").substringBefore('\n').trim()
val sentryCocoaSha256 =
    "a59b69fcdbe19a30f376d83b1f3a387d05d5b9ee6064d7f62d48b4a6320c6625" // gitleaks:allow (a checksum)
val sentryCocoaZip = configurations.create("sentryCocoa") {
    isCanBeConsumed = false
    isTransitive = false
}
dependencies { add(sentryCocoaZip.name, "io.sentry.native:Sentry-Dynamic:$sentryCocoaVersion@xcframework.zip") }
val sentryCocoaDirectory = layout.buildDirectory.dir("sentry-cocoa/$sentryCocoaVersion")
val unpackSentryCocoa = tasks.register<Exec>("unpackSentryCocoa") {
    val zip: FileCollection = sentryCocoaZip
    val want = sentryCocoaSha256
    val version = sentryCocoaVersion
    val into = sentryCocoaDirectory.get().asFile
    inputs.files(zip)
    inputs.property("sha256", want)
    outputs.dir(into)
    doFirst {
        val digest = MessageDigest.getInstance("SHA-256")
        DigestInputStream(zip.singleFile.inputStream(), digest).use { it.copyTo(OutputStream.nullOutputStream()) }
        val got = digest.digest().joinToString("") { "%02x".format(it) }
        check(got == want) { "Sentry Cocoa $version is not the file pinned here: $got" }
        into.deleteRecursively()
    }
    // ditto keeps the symbolic links inside the frameworks.
    executable = "/usr/bin/ditto"
    argumentProviders.add(
        CommandLineArgumentProvider {
            listOf("-x", "-k", zip.singleFile.absolutePath, into.absolutePath)
        }
    )
}
kotlin.targets.withType<KotlinNativeTarget>().configureEach {
    val slice = if (name == "iosSimulatorArm64") "ios-arm64_x86_64-simulator" else "ios-arm64"
    val framework = sentryCocoaDirectory.get().dir("Sentry-Dynamic.xcframework/$slice").asFile.absolutePath
    binaries.withType<TestExecutable>().configureEach {
        linkerOpts("-F$framework", "-rpath", framework, "-framework", "Sentry")
        linkTaskProvider.configure { dependsOn(unpackSentryCocoa) }
    }
}

// Nothing about the build is sent anywhere.
skie {
    analytics {
        enabled.set(false)
    }
}

// The journeys test talks to a server only when one is named (`just mobile-e2e`).
tasks.withType<KotlinNativeSimulatorTest>().configureEach {
    val server = providers.environmentVariable("TRACKLET_E2E").orElse("")
    environment("SIMCTL_CHILD_TRACKLET_E2E", server.get())
    inputs.property("journeysServer", server)
    // Against a server, an old result says nothing.
    outputs.upToDateWhen { server.get().isEmpty() }
}
