import com.android.build.api.dsl.KotlinMultiplatformAndroidLibraryTarget

plugins {
    id("tracklet.feature")
    alias(libs.plugins.koin.compiler)
}

kotlin {
    // The screens' words are string resources, written from the repository's translations.
    targets.withType<KotlinMultiplatformAndroidLibraryTarget>().configureEach { androidResources.enable = true }
}
