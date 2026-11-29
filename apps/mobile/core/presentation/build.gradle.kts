// What both apps' screens say and how they arrange it, without any interface toolkit: Jetpack
// Compose reads it on Android and SwiftUI on iOS.
plugins {
    id("tracklet.kmp.library")
}

kotlin {
    sourceSets {
        commonMain.dependencies {
            api(project(":core:model"))
            api(libs.datetime)
        }
    }
}
