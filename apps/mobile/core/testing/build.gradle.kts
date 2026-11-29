// What the Android screenshot tests share: one way to draw a screen and compare it.
plugins {
    id("tracklet.kmp.android")
    id("tracklet.compose")
}

kotlin {
    sourceSets {
        androidMain.dependencies {
            api(libs.compose.runtime)
            // What every screen is also checked for: what a screen reader would find.
            implementation(libs.compose.ui.test)
            // The activity a UI test's content is put in.
            api(libs.androidx.compose.ui.test.manifest)
            api(libs.junit)
            api(libs.robolectric)
            implementation(libs.roborazzi)
            implementation(libs.roborazzi.compose)
        }
    }
}
