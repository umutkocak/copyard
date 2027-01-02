import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// The version stands in one place for every system: the Cargo.toml of the workspace.
val version: String = rootDir.resolve("../Cargo.toml").readLines()
    .first { it.startsWith("version = ") }.substringAfter('"').substringBefore('"')
val numbers: List<Int> = version.substringBefore('-').split('.').map(String::toInt)

// The key that signs releases is not in the repository. Without it, a release cannot be installed. A file
// says where it is: `file`, `alias` and `password`, one in each line.
val keystore: Properties? = rootDir.resolve(providers.environmentVariable("COPYARD_KEYSTORE").getOrElse("keystore.properties"))
    .takeIf { it.exists() }
    ?.let { file -> Properties().apply { file.inputStream().use(::load) } }

android {
    namespace = "io.github.umutkocak.copyard"
    compileSdk = 36

    defaultConfig {
        applicationId = "io.github.umutkocak.copyard"
        minSdk = 29
        targetSdk = 36
        versionCode = numbers[0] * 10_000 + numbers[1] * 100 + numbers[2]
        versionName = version
        // The lists of words the app unpacks for itself belong to one build of it.
        val lists = projectDir.resolve("src/main/res/raw").listFiles { file -> file.name.startsWith("words_") }.orEmpty()
        buildConfigField("String", "BUILT", "\"${lists.sumOf { it.length() }}\"")
        // Whoever wants GIFs brings a key of their own, so no build that others get has one. Only a trial build for the
        // phone of its maker may bring theirs along, with -Pcopyard.trial.
        val gifs = if (providers.gradleProperty("copyard.trial").isPresent) keystore?.getProperty("gifs").orEmpty() else ""
        buildConfigField("String", "GIF_KEY", "\"$gifs\"")
        // Some libraries bring files for every processor. Without the core for it, the app would be
        // installed there and not start.
        ndk.abiFilters += projectDir.resolve("src/main/jniLibs").list()?.toList() ?: listOf("arm64-v8a")
    }

    signingConfigs {
        if (keystore != null) {
            create("release") {
                storeFile = rootDir.resolve(keystore.getProperty("file"))
                storePassword = keystore.getProperty("password")
                keyAlias = keystore.getProperty("alias")
                keyPassword = keystore.getProperty("password")
            }
        }
    }

    buildTypes {
        debug {
            applicationIdSuffix = ".debug"
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.findByName("release")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    androidResources {
        generateLocaleConfig = true
    }
    packaging {
        resources.excludes += setOf("META-INF/*.version", "META-INF/**/LICENSE.txt", "kotlin/**", "DebugProbesKt.bin")
    }
    dependenciesInfo {
        // A block only Google can read has no place in an open app.
        includeInApk = false
        includeInBundle = false
    }
    lint {
        abortOnError = true
        checkDependencies = false
    }
}

kotlin {
    jvmToolchain(17)
}

dependencies {
    implementation("androidx.activity:activity-compose:1.12.2")
    implementation("androidx.compose.ui:ui:1.10.0")
    implementation("androidx.compose.foundation:foundation:1.10.0")
    implementation("androidx.compose.material3:material3:1.4.0")
    implementation("androidx.core:core-ktx:1.17.0")
    implementation("androidx.autofill:autofill:1.3.0")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.9.4")
    implementation("androidx.savedstate:savedstate-ktx:1.3.1")
    implementation("androidx.camera:camera-camera2:1.5.1")
    implementation("androidx.camera:camera-lifecycle:1.5.1")
    implementation("androidx.camera:camera-view:1.5.1")
    implementation("com.google.zxing:core:3.5.3")
    testImplementation("junit:junit:4.13.2")
    // Android brings this by itself, but not where the tests run.
    testImplementation("org.json:json:20250517")
}
