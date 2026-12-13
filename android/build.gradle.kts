// AGP 9.5 brings its own Kotlin plugin (2.2). The libraries used here are built with a newer
// Kotlin, so the plugin on the build classpath is raised to match.
buildscript {
    dependencies { classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.5.0") }
}
plugins {
    id("com.android.application") version "9.5.3" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.5.0" apply false
}
