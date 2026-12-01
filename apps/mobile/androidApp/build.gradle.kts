plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.compose.compiler)
    id("tracklet.licences")
}

// The version of both apps, in the lines Xcode reads too.
val versions = providers.fileContents(rootProject.layout.projectDirectory.file("version.xcconfig")).asText.get()
    .lines()
    .filter { '=' in it && !it.startsWith("//") }
    .associate { it.substringBefore('=').trim() to it.substringAfter('=').trim() }

// The Firebase project that carries push to Android, from the `google-services.json` its console
// gives, named in TRACKLET_FIREBASE or put beside this file (never committed). Without it the app
// is built without push.
val firebase: Map<String, String> = run {
    val named = providers.environmentVariable("TRACKLET_FIREBASE").orNull
    val given = layout.projectDirectory.file(named ?: "google-services.json")
    val text = providers.fileContents(given).asText.orNull ?: return@run emptyMap()

    @Suppress("UNCHECKED_CAST")
    fun Any?.map() = this as Map<String, Any?>

    @Suppress("UNCHECKED_CAST")
    fun Any?.list() = this as List<Any?>
    val file = groovy.json.JsonSlurper().parseText(text).map()
    val project = file["project_info"].map()
    val client = file["client"].list().map { it.map() }.first {
        it["client_info"].map()["android_client_info"].map()["package_name"] == "app.tavren.tracklet"
    }
    mapOf(
        "FIREBASE_APP_ID" to client["client_info"].map()["mobilesdk_app_id"].toString(),
        "FIREBASE_API_KEY" to client["api_key"].list().first().map()["current_key"].toString(),
        "FIREBASE_PROJECT_ID" to project["project_id"].toString(),
        "FIREBASE_SENDER_ID" to project["project_number"].toString()
    )
}

// Where the upload key is and how it opens: from the environment, never from this repository.
// Without it the release build is left unsigned, which is enough to measure and check it.
val keystore = providers.environmentVariable("TRACKLET_KEYSTORE").orNull

android {
    namespace = "app.tavren.tracklet.android"
    compileSdk = libs.versions.android.compileSdk.get().toInt()

    defaultConfig {
        applicationId = "app.tavren.tracklet"
        minSdk = libs.versions.android.minSdk.get().toInt()
        targetSdk = libs.versions.android.targetSdk.get().toInt()
        // CI numbers each of its builds; otherwise the file says.
        versionCode = providers.environmentVariable("TRACKLET_BUILD_NUMBER")
            .getOrElse(versions.getValue("CURRENT_PROJECT_VERSION")).toInt()
        versionName = versions.getValue("MARKETING_VERSION")
        listOf("FIREBASE_APP_ID", "FIREBASE_API_KEY", "FIREBASE_PROJECT_ID", "FIREBASE_SENDER_ID").forEach {
            buildConfigField("String", it, "\"${firebase[it].orEmpty()}\"")
        }
    }

    if (keystore != null) {
        signingConfigs.create("upload") {
            storeFile = file(keystore)
            storePassword = providers.environmentVariable("TRACKLET_KEYSTORE_PASSWORD").get()
            keyAlias = providers.environmentVariable("TRACKLET_KEY_ALIAS").get()
            keyPassword = providers.environmentVariable("TRACKLET_KEY_PASSWORD").get()
        }
    }

    buildTypes {
        debug {
            // The development server on the machine that runs the emulator.
            buildConfigField("String", "DEFAULT_SERVER", "\"http://10.0.2.2:8098\"")
        }
        release {
            signingConfig = signingConfigs.findByName("upload")
            buildConfigField("String", "DEFAULT_SERVER", "\"https://tracklet.tavren.app\"")
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
        }
        // Built as a release is, to measure it, but against the development server on this machine.
        create("benchmark") {
            initWith(getByName("release"))
            signingConfig = signingConfigs.getByName("debug")
            matchingFallbacks += "release"
            buildConfigField("String", "DEFAULT_SERVER", "\"http://10.0.2.2:8098\"")
        }
    }

    sourceSets.getByName("benchmark") {
        // It reaches that server the way a debug build does.
        manifest.srcFile("src/debug/AndroidManifest.xml")
        res.srcDir("src/debug/res")
    }

    lint {
        // A new warning is fixed or answered here when it appears, not collected.
        warningsAsErrors = true
        checkDependencies = true
        // Raised once a build against the newer behaviour has been tried on a device.
        disable += "OldTargetApi"
        // Library versions are updated on purpose, not because a newer one exists.
        disable += setOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion")
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin {
    jvmToolchain(21)
    compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) }
}

// A download stays small: the release build fails its check past this many bytes. It was 7.0 MB
// when the budget was set.
tasks.register("checkReleaseSize") {
    dependsOn("assembleRelease")
    val built = layout.buildDirectory.dir("outputs/apk/release")
    val budget = 10L * 1024 * 1024
    doLast {
        val apks = built.get().asFile.listFiles { file -> file.extension == "apk" }.orEmpty()
        check(apks.isNotEmpty()) { "no release APK to measure" }
        apks.forEach {
            check(it.length() <= budget) { "${it.name} is ${it.length()} bytes, over the budget of $budget" }
        }
    }
}

dependencies {
    implementation(project(":shared"))
    implementation(project(":core:designsystem"))
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.core)
    implementation(libs.androidx.splashscreen)
    implementation(libs.compose.material3)
    implementation(libs.compose.foundation)
    implementation(libs.koin.android)
    implementation(libs.firebase.messaging)
}
