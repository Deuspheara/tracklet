import co.touchlab.skie.configuration.FlowInterop
import co.touchlab.skie.configuration.SealedInterop
import org.jetbrains.kotlin.gradle.plugin.mpp.KotlinNativeTarget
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

kotlin {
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
        }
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
        }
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
