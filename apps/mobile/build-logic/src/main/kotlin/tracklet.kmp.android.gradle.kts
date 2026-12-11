// A Kotlin Multiplatform module built for Android, one namespace derived from its path.
import com.android.build.api.dsl.KotlinMultiplatformAndroidLibraryTarget
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("org.jetbrains.kotlin.multiplatform")
    id("com.android.kotlin.multiplatform.library")
}

val libs = the<VersionCatalogsExtension>().named("libs")

fun version(name: String) = libs.findVersion(name).get().requiredVersion

kotlin {
    jvmToolchain(21)

    targets.withType<KotlinMultiplatformAndroidLibraryTarget>().configureEach {
        namespace = "app.tavren.tracklet" + project.path.replace(':', '.').replace("-", "")
        compileSdk = version("android-compileSdk").toInt()
        minSdk = version("android-minSdk").toInt()
        compilerOptions { jvmTarget.set(JvmTarget.JVM_17) }
        // Unit tests of the shared code run on the JVM.
        // Resources are there for the screenshot tests, which draw real screens.
        withHostTest { isIncludeAndroidResources = true }
    }

    sourceSets {
        commonTest.dependencies { implementation(kotlin("test")) }
    }
}

// Words follow the language of the machine, so the tests ask for English whatever it is.
tasks.withType<Test>().configureEach {
    systemProperty("user.language", "en")
    systemProperty("user.country", "US")
}
