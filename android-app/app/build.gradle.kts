// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.
import java.util.Properties
import org.gradle.api.tasks.testing.logging.TestExceptionFormat
import org.gradle.api.tasks.testing.logging.TestLogEvent

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.compose)
    alias(libs.plugins.serialization)
}

val signing = Properties().apply {
    val file = rootProject.file("signing.properties")
    if (file.exists()) file.inputStream().use(::load)
}

android {
    namespace = "io.github.spetnaz971.directec"
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }
    buildToolsVersion = "37.0.0"
    System.getenv("ANDROID_NDK_HOME")?.let { ndkPath = it }

    defaultConfig {
        applicationId = when (providers.gradleProperty("directec.package").orNull ?: "original") {
            "original" -> "com.direct.EC"
            "redmagic" -> "com.miHoYo.Yuanshen"
            "antutu" -> "com.antutu.ABenchMark"
            else -> error("Unknown directec.package value")
        }
        minSdk = 31
        targetSdk = 36
        versionCode = 30104
        versionName = "3.1.4"
        ndk { abiFilters += "arm64-v8a" }
    }

    signingConfigs {
        if (signing.isNotEmpty()) {
            create("release") {
                storeFile = rootProject.file(signing.getProperty("storeFile"))
                storePassword = signing.getProperty("storePassword")
                keyAlias = signing.getProperty("keyAlias")
                keyPassword = signing.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            isDebuggable = providers.gradleProperty("directec.debuggable").isPresent
            isShrinkResources = false
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.findByName("release")
        }
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    packaging.jniLibs.useLegacyPackaging = true
    packaging.jniLibs.keepDebugSymbols += listOf("**/libdirectec_steam.so", "**/libdirectec_ngx.so")

    testOptions.unitTests {
        isIncludeAndroidResources = true
        all { test ->
            test.systemProperty("roborazzi.test.record", "true")
            test.systemProperty("directec.pictures", layout.buildDirectory.dir("pictures").get().asFile.path)
            test.testLogging.quiet {
                events(TestLogEvent.FAILED)
                exceptionFormat = TestExceptionFormat.FULL
            }
            System.getenv("DIRECTEC_MAVEN_LOCAL")?.let { test.systemProperty("maven.repo.local", it) }
        }
    }

    lint {
        abortOnError = true
        warningsAsErrors = true
        disable += listOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion")
        disable += "UnusedAttribute"
        disable += "OldTargetApi"
        disable += "ChromeOsAbiSupport"
    }
}

kotlin {
    jvmToolchain(21)
    compilerOptions.allWarningsAsErrors = true
}

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.activity.compose)
    implementation(libs.compose.material3)
    implementation(libs.compose.ui)
    implementation(libs.core.ktx)
    implementation(libs.coroutines.android)
    implementation(libs.lifecycle.runtime)
    implementation(libs.lifecycle.viewmodel)
    implementation(libs.serialization.json)
    implementation(libs.webkit)

    testImplementation(libs.junit)
    testImplementation(libs.coroutines.test)
    testImplementation(platform(libs.compose.bom))
    testImplementation(libs.compose.ui.test)
    testImplementation(libs.robolectric)
    testImplementation(libs.roborazzi)
    testImplementation(libs.roborazzi.compose)
    debugImplementation(libs.compose.ui.test.manifest)
}
