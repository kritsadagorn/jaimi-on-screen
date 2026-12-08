// Jaimi for Android: a Kotlin shell (the floating Jaimi, the chat, permissions, alarms, notifications) around the
// Rust core in crates/jaimi-phone. Build both with scripts/build-android.sh.
plugins {
    id("com.android.application")
}

android {
    namespace = "io.github.kritsadagorn.jaimi"
    compileSdk = 36

    defaultConfig {
        applicationId = "io.github.kritsadagorn.jaimi"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
    }

    sourceSets {
        getByName("main") {
            // the mascot sheet and the font, shared with the desktop app
            assets.srcDir("../../../assets/mascot/out")
            assets.srcDir("../../../assets/fonts/Anuphan")
            // libjaimi_phone.so, put here by scripts/build-android.sh
            jniLibs.srcDir("build/rust/jniLibs")
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}
