import java.util.Properties

plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

val keyProps = Properties().apply {
    rootProject.file("key.properties")
        .takeIf { it.exists() }
        ?.inputStream()
        ?.use { load(it) }
}

android {
    namespace = "com.adyr27.renewpane"
    compileSdk = 36
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        applicationId = "com.adyr27.renewpane"
        minSdk = 26
        targetSdk = 36
        versionCode = flutter.versionCode
        versionName = flutter.versionName
        ndk {
            abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64")
        }
    }

    signingConfigs {
        create("release") {
            if (!keyProps.isEmpty) {
                storeFile = file(keyProps.getProperty("storeFile"))
                keyAlias = keyProps.getProperty("keyAlias")
                storePassword = System.getenv("RENEWPANE_STORE_PASSWORD")
                keyPassword = System.getenv("RENEWPANE_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            signingConfig = if (keyProps.isEmpty) null else signingConfigs.getByName("release")
        }
    }
}

gradle.taskGraph.whenReady {
    val isRelease = allTasks.any { it.name.contains("Release") }
    if (isRelease &&
        (!rootProject.file("key.properties").exists() ||
            System.getenv("RENEWPANE_STORE_PASSWORD").isNullOrEmpty() ||
            System.getenv("RENEWPANE_KEY_PASSWORD").isNullOrEmpty())
    ) {
        throw GradleException(
            "Release keystore not set up. See mobile/README signing section. Never use debug keys for release."
        )
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.15.0")
}

flutter {
    source = "../.."
}
