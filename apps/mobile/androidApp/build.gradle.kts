import com.android.build.api.artifact.SingleArtifact
import com.android.build.api.variant.BuildConfigField
import java.nio.ByteBuffer
import java.security.MessageDigest
import java.util.UUID

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.compose.compiler)
    alias(libs.plugins.baselineprofile)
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

// Where crash reports go (docs/sentry.md): given by the release workflow, never by this repository.
// A build without a DSN reports nothing and offers no switch.
val sentry = listOf(
    "SENTRY_DSN" to "TRACKLET_SENTRY_DSN",
    "SENTRY_RELEASE" to "TRACKLET_SENTRY_RELEASE",
    "SENTRY_ENVIRONMENT" to "TRACKLET_SENTRY_ENVIRONMENT"
).associate { (field, variable) ->
    val value = providers.environmentVariable(variable).getOrElse("").trim()
    check('"' !in value && '\\' !in value) { "$variable holds a quote or a backslash" }
    field to value
}

// Session replay is never turned on: its module only makes the app larger.
configurations.configureEach { exclude(group = "io.sentry", module = "sentry-android-replay") }

// Where the upload key is and how it opens: from the environment, never from this repository.
// Without it the release build is left unsigned, which is enough to measure and check it.
val keystore = providers.environmentVariable("TRACKLET_KEYSTORE").orNull

// The development server that the builds made to be measured talk to, as the emulator sees it.
// `-Ptracklet.measuredServer=` names another one.
val measuredServer = providers.gradleProperty("tracklet.measuredServer").getOrElse("http://10.0.2.2:8098")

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
        sentry.forEach { (field, value) -> buildConfigField("String", field, "\"$value\"") }
    }

    if (keystore != null) {
        signingConfigs.create("upload") {
            storeFile = file(keystore)
            storePassword = providers.environmentVariable("TRACKLET_KEYSTORE_PASSWORD").get()
            keyAlias = providers.environmentVariable("TRACKLET_KEY_ALIAS").get()
            keyPassword = providers.environmentVariable("TRACKLET_KEY_PASSWORD").get()
        }
    }

    // The app speaks English and French. Libraries bring some eighty languages with them, which
    // would add weight and show a few foreign words on an English screen.
    androidResources { localeFilters += listOf("en", "fr") }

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
        }
    }

    // The two builds the baseline profile plugin makes, to record the profile and to measure it,
    // are signed like a debug build, as `benchmark` is.
    buildTypes.configureEach {
        if (name != "nonMinifiedRelease" && name != "benchmarkRelease") return@configureEach
        signingConfig = signingConfigs.getByName("debug")
    }

    listOf("benchmark", "nonMinifiedRelease", "benchmarkRelease").forEach {
        sourceSets.maybeCreate(it).apply {
            // It reaches that server the way a debug build does.
            manifest.srcFile("src/debug/AndroidManifest.xml")
            res.srcDir("src/debug/res")
        }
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
// when the budget was set at 10 MB. Crash reports (TRK-190) took the APK to 10.8 MB: Sentry's
// native crash library is 0.6 to 0.9 MB for each of the four ABIs (3.3 MB here), and Play's
// download for one phone carries one ABI. 12 MB leaves the same room as before.
tasks.register("checkReleaseSize") {
    dependsOn("assembleRelease")
    val built = layout.buildDirectory.dir("outputs/apk/release")
    val budget = 12L * 1024 * 1024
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
    // Installs the profile of an APK that no store compiled for the phone.
    implementation(libs.androidx.profileinstaller)
    baselineProfile(project(":baselineprofile"))
}

// What Android compiles ahead of time, and lays first in the dex files, from the journeys of
// :baselineprofile. Generated on demand (docs/mobile-release.md) and kept in src/main, so that
// every optimised build has it.
baselineProfile {
    mergeIntoMain = true
    saveInSrc = true
    automaticGenerationDuringBuild = false
}

/**
 * The id Sentry gives an R8 mapping: a UUID v5 of the file, in a namespace that is itself the
 * UUID v5 of "guardsquare.com" (`ProguardMapping::uuid` in getsentry/rust-proguard). The release
 * workflow uploads the mapping with `sentry-cli upload-proguard`, which names it the same way.
 */
abstract class SentryMappingId : DefaultTask() {
    @get:InputFile
    abstract val mapping: RegularFileProperty

    @get:OutputDirectory
    abstract val into: DirectoryProperty

    private fun uuid5(namespace: UUID, name: ByteArray): UUID {
        val bytes = ByteBuffer.allocate(
            16
        ).putLong(namespace.mostSignificantBits).putLong(namespace.leastSignificantBits)
        val hash = MessageDigest.getInstance("SHA-1").run {
            update(bytes.array())
            digest(name)
        }
        hash[6] = (hash[6].toInt() and 0x0f or 0x50).toByte()
        hash[8] = (hash[8].toInt() and 0x3f or 0x80).toByte()
        val read = ByteBuffer.wrap(hash, 0, 16)
        return UUID(read.long, read.long)
    }

    @TaskAction
    fun write() {
        val dns = UUID.fromString("6ba7b810-9dad-11d1-80b4-00c04fd430c8")
        val id = uuid5(uuid5(dns, "guardsquare.com".toByteArray()), mapping.get().asFile.readBytes())
        into.get().file("sentry-debug-meta.properties").asFile.writeText("io.sentry.ProguardUuids=$id\n")
        logger.lifecycle("Sentry mapping id: $id")
    }
}

// A shrunk build carries its mapping's id, which Sentry's SDK reads from this asset and sends with
// each report, so that Sentry finds the mapping to name its frames (docs/sentry.md).
androidComponents {
    // Set on the variants: the plugin's builds copy `release`, its server included, after the
    // build types above are read, and what is measured must never talk to production.
    onVariants { variant ->
        if (variant.buildType !in listOf("benchmark", "nonMinifiedRelease", "benchmarkRelease")) return@onVariants
        variant.buildConfigFields?.put("DEFAULT_SERVER", BuildConfigField("String", "\"$measuredServer\"", null))
        // The plugin also gives its two builds release's manifest, over the one set above, which
        // is what lets them reach that server over plain HTTP.
        if (variant.buildType != "benchmark") {
            variant.sources.manifests.addStaticManifestFile("src/debug/AndroidManifest.xml")
        }
    }
    onVariants { variant ->
        if (!variant.isMinifyEnabled) return@onVariants
        val name = variant.name.replaceFirstChar(Char::uppercase)
        val task = tasks.register<SentryMappingId>("sentryMappingId$name") {
            mapping.set(variant.artifacts.get(SingleArtifact.OBFUSCATION_MAPPING_FILE))
        }
        variant.sources.assets?.addGeneratedSourceDirectory(task, SentryMappingId::into)
    }
}
