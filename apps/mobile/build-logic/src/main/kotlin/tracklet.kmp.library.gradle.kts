// A shared Kotlin module: Android and iOS targets.
plugins {
    id("tracklet.kmp.android")
}

kotlin {
    iosArm64()
    iosSimulatorArm64()
}
