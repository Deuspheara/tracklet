// The list of licences each app ships with (`apps/mobile/licences/README.md`): an asset of every
// Android build, and for the iPhone app a file its Xcode build copies into the bundle.
import com.android.build.api.variant.ApplicationAndroidComponentsExtension

pluginManager.withPlugin("com.android.application") {
    extensions.configure<ApplicationAndroidComponentsExtension> {
        onVariants { variant ->
            val name = "licences${variant.name.replaceFirstChar(Char::uppercase)}"
            val task = collectLicences(name, "${variant.name}RuntimeClasspath")
            variant.sources.assets?.addGeneratedSourceDirectory(task, CollectLicences::into)
        }
    }
}

pluginManager.withPlugin("org.jetbrains.kotlin.multiplatform") {
    collectLicences("iosLicences", "iosArm64CompileKlibraries")
}
