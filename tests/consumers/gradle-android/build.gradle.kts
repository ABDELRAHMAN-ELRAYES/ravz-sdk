// Fresh Gradle Android consumer fixture enabling R8 (`isMinifyEnabled = true`) over `ravz-core.aar` (`§14.4`, `§17.3`).

plugins {
    id("com.android.application")
    kotlin("android")
}

android {
    namespace = "dev.ravz.consumer"
    compileSdk = 34

    defaultConfig {
        applicationId = "dev.ravz.consumer"
        minSdk = 24
        targetSdk = 34
        versionCode = 1
        versionName = "0.1.0"
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
        }
    }
}

dependencies {
    implementation(files("../../../dist/android/ravz-core.aar"))
    implementation("net.java.dev.jna:jna:5.14.0@aar")
}
