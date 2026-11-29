plugins {
    id("tracklet.kmp.library")
    alias(libs.plugins.kotlin.serialization)
    alias(libs.plugins.ksp)
    alias(libs.plugins.room)
}

// Every version of the schema is written here and committed, so that a migration can be checked
// against what phones hold.
room3 {
    schemaDirectory("$projectDir/schemas")
}

kotlin {
    compilerOptions {
        // Room declares the database's constructor as an expect object.
        freeCompilerArgs.add("-Xexpect-actual-classes")
    }

    sourceSets {
        commonMain.dependencies {
            api(project(":core:model"))
            api(libs.coroutines.core)
            implementation(libs.room.runtime)
            implementation(libs.sqlite.bundled)
            implementation(libs.koin.core)
        }
        androidMain.dependencies { implementation(libs.koin.android) }
        commonTest.dependencies { implementation(libs.coroutines.test) }
    }
}

dependencies {
    add("kspAndroid", libs.room.compiler)
    add("kspIosArm64", libs.room.compiler)
    add("kspIosSimulatorArm64", libs.room.compiler)
}
