import com.android.build.api.dsl.KotlinMultiplatformAndroidLibraryTarget

plugins {
    id("tracklet.feature")
    alias(libs.plugins.koin.compiler)
}

kotlin {
    // The screens' words are string resources, written from i18n/.
    targets.withType<KotlinMultiplatformAndroidLibraryTarget>().configureEach { androidResources.enable = true }

    sourceSets {
        androidMain.dependencies {
            implementation(libs.navigationevent.compose)
        }
    }
}
