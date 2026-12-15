/**
 * Records the Android app's baseline and startup profiles, and measures what they give. Both need
 * an emulator or phone (Android 13 or later) and a development server with the seeded data:
 *
 *     ./gradlew :androidApp:generateBaselineProfile
 *     ./gradlew :baselineprofile:connectedBenchmarkReleaseAndroidTest
 */
plugins {
    alias(libs.plugins.android.test)
    alias(libs.plugins.baselineprofile)
}

android {
    namespace = "app.tavren.tracklet.baselineprofile"
    compileSdk = libs.versions.android.compileSdk.get().toInt()

    defaultConfig {
        // Macrobenchmarks start at Android 7.
        minSdk = 28
        targetSdk = libs.versions.android.targetSdk.get().toInt()
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    targetProjectPath = ":androidApp"

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin {
    jvmToolchain(21)
    compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) }
}

baselineProfile {
    useConnectedDevices = true
}

dependencies {
    implementation(libs.androidx.junit)
    implementation(libs.benchmark.macro)
    implementation(libs.uiautomator)
}
