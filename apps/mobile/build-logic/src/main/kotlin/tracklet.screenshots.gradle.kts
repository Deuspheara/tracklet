// Screenshot tests of a module's Android screens: drawn on the JVM by Robolectric and compared
// with the pictures in the module's `screenshots` folder. `-Precord` draws them anew.
plugins {
    id("tracklet.compose")
}

extensions.configure<org.jetbrains.kotlin.gradle.dsl.KotlinMultiplatformExtension> {
    sourceSets {
        named { it == "androidHostTest" }.configureEach {
            dependencies { implementation(project(":core:testing")) }
        }
    }
}

val record = providers.gradleProperty("record").isPresent

tasks.withType<Test>().configureEach {
    systemProperty(if (record) "roborazzi.test.record" else "roborazzi.test.verify", "true")
    inputs.property("recordScreenshots", record)
    inputs.files(fileTree("screenshots")).withPropertyName("screenshots").withPathSensitivity(PathSensitivity.RELATIVE)
}
