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

    flavorDimensions += "distribution"
    productFlavors {
        create("github") {
            dimension = "distribution"
            buildConfigField("boolean", "UPDATES_ENABLED", "true")
            buildConfigField("String", "DISTRIBUTION_CHANNEL", "\"github\"")
        }
        create("foss") {
            dimension = "distribution"
            buildConfigField("boolean", "UPDATES_ENABLED", "false")
            buildConfigField("String", "DISTRIBUTION_CHANNEL", "\"foss\"")
        }
    }

    buildFeatures {
        buildConfig = true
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
    val isRelease = allTasks.any {
        it.name.contains("Release") && !it.name.equals("verifyFossPurity", ignoreCase = true)
    }
    val allowUnsignedFoss = project.hasProperty("fossUnsigned") || project.hasProperty("fdroidUnsigned")
    if (isRelease &&
        !allowUnsignedFoss &&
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
    // 100% FOSS QR Scanner (Apache-2.0 AndroidX CameraX + pure-Java Apache-2.0 ZXing Core)
    // ZERO com.google.android.gms, ZERO com.google.mlkit, ZERO Firebase!
    val cameraxVersion = "1.4.2"
    implementation("androidx.camera:camera-core:$cameraxVersion")
    implementation("androidx.camera:camera-camera2:$cameraxVersion")
    implementation("androidx.camera:camera-lifecycle:$cameraxVersion")
    implementation("androidx.camera:camera-view:$cameraxVersion")
    implementation("com.google.zxing:core:3.5.3")
}

// Automated FOSS purity check — fails build if any proprietary Google binary sneaks in!
tasks.register("verifyFossPurity") {
    doLast {
        val cfg = configurations.getByName("fossReleaseRuntimeClasspath")
        val forbidden = listOf("com.google.android.gms", "com.google.mlkit", "com.google.firebase", "play-services")
        val allIds = cfg.incoming.resolutionResult.allComponents
            .mapNotNull { (it.id as? org.gradle.api.artifacts.component.ModuleComponentIdentifier) }
            .map { "${it.group}:${it.module}:${it.version}" }
            .distinct()
            .sorted()
        val hits = allIds.filter { id ->
            forbidden.any { id.contains(it, ignoreCase = true) }
        }
        if (hits.isNotEmpty()) {
            throw GradleException("FOSS purity violation! Proprietary artifacts found: $hits")
        }
        println("FOSS purity check PASSED: 0 proprietary artifacts among ${allIds.size} resolved modules in fossReleaseRuntimeClasspath.")
    }
}

flutter {
    source = "../.."
}
