plugins {
    id("tracklet.feature")
    alias(libs.plugins.koin.compiler)
}

kotlin {
    sourceSets {
        androidMain.dependencies {
            implementation(libs.navigationevent.compose)
        }
    }
}
