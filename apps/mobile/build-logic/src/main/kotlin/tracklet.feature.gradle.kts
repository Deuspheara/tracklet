// A feature: its view models, shared with both apps, and its Android screens with their pictures.
plugins {
    id("tracklet.kmp.library")
    id("tracklet.screenshots")
}

val libs = the<VersionCatalogsExtension>().named("libs")

fun library(name: String) = libs.findLibrary(name).get()

kotlin {
    sourceSets {
        commonMain.dependencies {
            implementation(project(":core:data"))
            implementation(project(":core:presentation"))
            implementation(library("lifecycle-viewmodel"))
            implementation(library("koin-core-viewmodel"))
        }
        commonTest.dependencies {
            implementation(library("coroutines-test"))
        }
        androidMain.dependencies {
            implementation(project(":core:designsystem"))
            implementation(library("lifecycle-runtime-compose"))
            implementation(library("koin-compose-viewmodel"))
        }
    }
}
