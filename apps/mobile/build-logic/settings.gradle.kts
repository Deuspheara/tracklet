rootProject.name = "build-logic"

// The plugins of this build (`kotlin-dsl`). Without this block Gradle takes them from the plugin
// portal alone, which sends most of their files on to Maven Central itself.
pluginManagement {
    repositories {
        // Google's mirror of Maven Central first, as in ../settings.gradle.kts.
        maven("https://maven-central.storage-download.googleapis.com/maven2/")
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositories {
        // Google's mirror of Maven Central first, as in ../settings.gradle.kts.
        maven("https://maven-central.storage-download.googleapis.com/maven2/")
        google()
        mavenCentral()
        gradlePluginPortal()
    }
    versionCatalogs {
        create("libs") { from(files("../gradle/libs.versions.toml")) }
    }
}
