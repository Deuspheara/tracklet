rootProject.name = "build-logic"

// The plugins of this build (`kotlin-dsl`). Without this block Gradle takes them from the plugin
// portal alone, which sends most of their files on to Maven Central itself.
pluginManagement {
    repositories {
        maven {
            name = "mavenCentralMirror"
            url = uri("https://maven-central.storage-download.googleapis.com/maven2/")
        }
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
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
    versionCatalogs {
        create("libs") { from(files("../gradle/libs.versions.toml")) }
    }
}
