plugins {
    id("tracklet.kmp.library")
    alias(libs.plugins.kotlin.serialization)
    alias(libs.plugins.koin.compiler)
}

kotlin {
    sourceSets {
        commonMain.dependencies {
            api(project(":core:model"))
            api(libs.coroutines.core)
            implementation(project(":core:network"))
            implementation(project(":core:database"))
            implementation(libs.koin.core)
            implementation(libs.serialization.json)
        }
        commonTest.dependencies {
            implementation(libs.coroutines.test)
        }
    }
}
