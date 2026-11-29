// The Android app's components, in Jetpack Compose.
plugins {
    id("tracklet.kmp.android")
    id("tracklet.screenshots")
}

kotlin {
    sourceSets {
        androidMain.dependencies {
            api(project(":core:model"))
            api(project(":core:presentation"))
            api(libs.datetime)
            implementation(libs.coil.compose)
            // Pictures come over the same Ktor engines as everything else.
            implementation(libs.coil.network)
            // The system's own pickers and camera.
            implementation(libs.filekit.dialogs)
            implementation(libs.navigationevent.compose)
        }
        getByName("androidHostTest").dependencies {
            implementation(kotlin("test"))
        }
    }
}
