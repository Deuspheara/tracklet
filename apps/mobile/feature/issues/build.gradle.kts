plugins {
    id("tracklet.feature")
    alias(libs.plugins.koin.compiler)
}

kotlin {
    sourceSets {
        // Keys and a mouse driven through the screens.
        getByName("androidHostTest").dependencies {
            implementation(libs.compose.ui.test)
        }
    }
}
