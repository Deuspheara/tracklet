// The Android interface of a module, in Jetpack Compose. iOS has its own, in SwiftUI, so the
// compiler plugin and the libraries are Android's alone.
import org.jetbrains.kotlin.gradle.dsl.KotlinMultiplatformExtension
import org.jetbrains.kotlin.gradle.plugin.KotlinPlatformType

plugins {
    id("org.jetbrains.kotlin.plugin.compose")
}

val libs = the<VersionCatalogsExtension>().named("libs")

fun library(name: String) = libs.findLibrary(name).get()

composeCompiler {
    targetKotlinPlatforms.set(setOf(KotlinPlatformType.androidJvm))
}

extensions.configure<KotlinMultiplatformExtension> {
    sourceSets {
        named { it == "androidMain" }.configureEach {
            dependencies {
                implementation(library("compose-runtime"))
                implementation(library("compose-foundation"))
                implementation(library("compose-ui"))
                implementation(library("compose-material3"))
            }
        }
    }
}
