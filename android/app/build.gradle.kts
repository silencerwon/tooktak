import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

// The Rust core lives in the repository this project sits in.
val repo: File = rootProject.projectDir.parentFile
val rustLibs = layout.buildDirectory.dir("rust/jniLibs")
val rustBindings = layout.buildDirectory.dir("rust/kotlin")
val ndkVersionUsed = "30.0.16248370"

fun sdkDir(): String {
    val local = rootProject.file("local.properties")
    val fromFile = if (local.isFile) {
        Properties().apply { local.inputStream().use(::load) }.getProperty("sdk.dir")
    } else {
        null
    }
    return fromFile ?: System.getenv("ANDROID_HOME")
        ?: "${System.getProperty("user.home")}/Library/Android/sdk"
}

// Gradle started from Android Studio does not have the shell's PATH.
fun Exec.withCargo() {
    val home = System.getProperty("user.home")
    val path = listOf("$home/.cargo/bin", "/opt/homebrew/opt/rustup/bin", "/opt/homebrew/bin")
    environment("PATH", (path + System.getenv("PATH")).joinToString(File.pathSeparator))
    environment("ANDROID_NDK_HOME", "${sdkDir()}/ndk/$ndkVersionUsed")
    workingDir = repo
}

val rustSources = fileTree(repo.resolve("crates")) { exclude("**/target/**") } +
    files(repo.resolve("Cargo.toml"), repo.resolve("Cargo.lock"))

// Builds tooktak-mobile for the phone (arm64 only) into the build folder.
val cargoBuild = tasks.register<Exec>("cargoBuild") {
    withCargo()
    inputs.files(rustSources)
    outputs.dir(rustLibs)
    commandLine(
        "cargo", "ndk", "-t", "arm64-v8a", "-o", rustLibs.get().asFile.path,
        "build", "-p", "tooktak-mobile", "--release",
    )
}

// Writes the Kotlin bindings from the library that was just built, so the two always match.
val uniffiBindings = tasks.register<Exec>("uniffiBindings") {
    dependsOn(cargoBuild)
    withCargo()
    inputs.files(rustSources)
    outputs.dir(rustBindings)
    commandLine(
        "cargo", "run", "--quiet", "-p", "tooktak-mobile", "--features", "bindgen",
        "--bin", "uniffi-bindgen", "--", "generate",
        "--library", "target/aarch64-linux-android/release/libtooktak_mobile.so",
        "--language", "kotlin", "--no-format",
        "--out-dir", rustBindings.get().asFile.path,
    )
}

android {
    namespace = "io.github.silencerwon.tooktak"
    // Compose 1.13 needs the 37.1 APIs or later.
    compileSdk { version = release(37) { minorApiLevel = 2 } }
    defaultConfig {
        applicationId = "io.github.silencerwon.tooktak"
        minSdk = 26
        targetSdk = 37
        versionCode = 1
        versionName = "0.1.0"
        ndk { abiFilters += "arm64-v8a" }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    // Both folders are written by the Rust tasks before anything is compiled (see preBuild).
    sourceSets["main"].jniLibs.srcDir(rustLibs.get().asFile)
    sourceSets["main"].kotlin.srcDir(rustBindings.get().asFile)
}

tasks.named("preBuild") { dependsOn(uniffiBindings) }

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-core:1.7.8")
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.navigation:navigation-compose:2.10.2")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.11.1")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.11.1")
    implementation("androidx.lifecycle:lifecycle-process:2.11.1")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-play-services:1.11.0")
    implementation("com.google.android.gms:play-services-auth:22.0.0")
    implementation("com.google.mlkit:genai-prompt:1.0.0-beta5")
    implementation("io.coil-kt.coil3:coil-compose:3.6.3")
    // UniFFI's Kotlin bindings call the Rust library through JNA.
    implementation("net.java.dev.jna:jna:5.19.1@aar")

    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.11.0")
    testImplementation("net.java.dev.jna:jna:5.19.1")
}
