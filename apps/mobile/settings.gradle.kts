rootProject.name = "tracklet-mobile"

pluginManagement {
    includeBuild("build-logic")
    repositories {
        google()
        // Maven Central through Google's mirror first: GitHub's shared runners are often refused
        // by Central itself (429), and a release builds without a cache. Central stays as the
        // fallback for anything the mirror has not copied yet.
        maven {
            name = "mavenCentralMirror"
            url = uri("https://maven-central.storage-download.googleapis.com/maven2/")
        }
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        // Maven Central through Google's mirror first: GitHub's shared runners are often refused
        // by Central itself (429), and a release builds without a cache. Central stays as the
        // fallback for anything the mirror has not copied yet.
        maven {
            name = "mavenCentralMirror"
            url = uri("https://maven-central.storage-download.googleapis.com/maven2/")
        }
        mavenCentral()
        // Sentry Cocoa as released on GitHub, which the iOS tests link (shared/build.gradle.kts).
        exclusiveContent {
            forRepository {
                ivy {
                    name = "sentryCocoaReleases"
                    url = uri("https://github.com/getsentry/sentry-cocoa/releases/download")
                    patternLayout { artifact("[revision]/[artifact].[ext]") }
                    metadataSources { artifact() }
                }
            }
            filter { includeModule("io.sentry.native", "Sentry-Dynamic") }
        }
    }
}

include(
    ":core:model",
    ":core:network",
    ":core:database",
    ":core:data",
    ":core:presentation",
    ":core:designsystem",
    ":core:testing",
    ":feature:auth",
    ":feature:issues",
    ":feature:compose",
    ":feature:inbox",
    ":feature:search",
    ":feature:browse",
    ":feature:settings",
    ":shared",
    ":androidApp"
)
