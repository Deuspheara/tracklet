rootProject.name = "tracklet-mobile"

pluginManagement {
    includeBuild("build-logic")
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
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
