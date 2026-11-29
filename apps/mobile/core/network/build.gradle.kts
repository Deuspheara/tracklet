plugins {
    id("tracklet.kmp.library")
    alias(libs.plugins.kotlin.serialization)
    alias(libs.plugins.koin.compiler)
}

kotlin {
    sourceSets {
        commonMain.dependencies {
            api(project(":core:model"))
            implementation(libs.koin.core)
            implementation(libs.coroutines.core)
            implementation(libs.serialization.json)
            implementation(libs.datetime)
            implementation(libs.ktor.client.core)
            implementation(libs.ktor.client.content.negotiation)
            implementation(libs.ktor.client.encoding)
            implementation(libs.ktor.serialization.json)
        }
        androidMain.dependencies { implementation(libs.ktor.client.okhttp) }
        iosMain.dependencies { implementation(libs.ktor.client.darwin) }
        commonTest.dependencies {
            implementation(libs.ktor.client.mock)
            implementation(libs.coroutines.test)
        }
    }
}

// The contract test reads the server's description, so a change to it runs the test again.
tasks.withType<Test>().configureEach {
    val description = rootProject.file("../web/openapi.json")
    inputs.file(description).withPathSensitivity(PathSensitivity.RELATIVE)
    // The words of a list's layout and the fields of its rows are in no description.
    listOf("crates/server/src/web/issues/display.rs", "crates/model/src/entities.rs").forEach {
        inputs.file(rootProject.file("../../$it")).withPathSensitivity(PathSensitivity.RELATIVE)
    }
    systemProperty("tracklet.openapi", description.absolutePath)
}
