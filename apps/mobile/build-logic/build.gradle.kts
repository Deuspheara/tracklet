plugins {
    `kotlin-dsl`
}

kotlin {
    jvmToolchain(21)
}

dependencies {
    implementation(libs.gradle.kotlin)
    implementation(libs.gradle.android)
    implementation(libs.gradle.compose.compiler)
    testImplementation(kotlin("test"))
}

tasks.test {
    useJUnitPlatform()
}
