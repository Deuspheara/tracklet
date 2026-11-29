plugins {
    id("tracklet.kmp.library")
    alias(libs.plugins.kotlin.serialization)
}

kotlin {
    sourceSets {
        commonMain.dependencies {
            // The types are also what the database and the queue of changes keep.
            api(libs.serialization.json)
        }
    }
}
