plugins {
    id("com.android.application") version "8.13.2" apply false
    id("org.jetbrains.kotlin.android") version "2.2.21" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.2.21" apply false
}

// Keeps the output of the build out of this folder, for example when a cloud looks after it.
providers.environmentVariable("COPYARD_ANDROID_BUILD").orNull?.let { folder ->
    allprojects { layout.buildDirectory = file(folder).resolve(name) }
}
