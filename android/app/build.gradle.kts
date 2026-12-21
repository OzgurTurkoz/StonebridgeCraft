plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

val releaseKeystorePath = (findProperty("RELEASE_KEYSTORE_PATH") as? String ?: System.getenv("RELEASE_KEYSTORE_PATH"))
    ?.trim()?.takeIf { it.isNotEmpty() }
val releaseStorePassword = (findProperty("RELEASE_STORE_PASSWORD") as? String ?: System.getenv("RELEASE_STORE_PASSWORD"))
    ?.takeIf { it.isNotEmpty() }
val releaseKeyAlias = (findProperty("RELEASE_KEY_ALIAS") as? String ?: System.getenv("RELEASE_KEY_ALIAS"))
    ?.trim()?.takeIf { it.isNotEmpty() }
val releaseKeyPassword = (findProperty("RELEASE_KEY_PASSWORD") as? String ?: System.getenv("RELEASE_KEY_PASSWORD"))
    ?.takeIf { it.isNotEmpty() }
val hasReleaseSigning = releaseKeystorePath != null &&
    file(releaseKeystorePath).exists() &&
    releaseStorePassword != null &&
    releaseKeyAlias != null &&
    releaseKeyPassword != null

android {
    namespace = "com.kastamonushop.app"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.kastamonushop.app"
        minSdk = 29 // Android 10+: guaranteed Vulkan 1.1 & modern SurfaceView
        targetSdk = 35
        versionCode = 275
        versionName = "4.3.10"

        ndk {
            abiFilters += listOf("arm64-v8a")
        }
    }

    signingConfigs {
        if (hasReleaseSigning) {
            create("release") {
                storeFile = file(releaseKeystorePath!!)
                storePassword = releaseStorePassword!!
                keyAlias = releaseKeyAlias!!
                keyPassword = releaseKeyPassword!!
                enableV1Signing = true
                enableV2Signing = true
                enableV3Signing = true
            }
        }
    }

    buildTypes {
        release {
            signingConfig = if (hasReleaseSigning) {
                signingConfigs.getByName("release")
            } else {
                signingConfigs.getByName("debug")
            }
            isDebuggable = false
            isMinifyEnabled = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    buildFeatures {
        compose = true
    }

    androidResources {
        noCompress += "onnx"
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
        }
    }
}

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2025.02.00")
    implementation(composeBom)
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.activity:activity-compose:1.10.0")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.8.7")
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.9.0")

    // Required by UniFFI-generated Kotlin bindings for libkastamonushop_ffi.so
    implementation("net.java.dev.jna:jna:5.15.0@aar")

    // Offline AI inference runtime (u2netp.onnx)
    implementation("com.microsoft.onnxruntime:onnxruntime-android:1.24.3")
}
