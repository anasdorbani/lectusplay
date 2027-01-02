plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

android {
    namespace = "app.lectusplay.player"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
        isCoreLibraryDesugaringEnabled = true // flutter_local_notifications
    }

    defaultConfig {
        applicationId = "app.lectusplay.player"
        // You can update the following values to match your application needs.
        // For more information, see: https://flutter.dev/to/review-gradle-config.
        minSdk = flutter.minSdkVersion
        targetSdk = flutter.targetSdkVersion
        // Uses the version code from pubspec.yaml. When using split APKs, 1000 * ABI_VERSION
        // is added automatically by Flutter. (https://developer.android.com/studio/build/configure-apk-splits#configure-APK-versions)
        // You can force using the value of versionCode by specifying the `-P force-version-code-ignoring-abi=true`
        // flag during build.
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    // "site" can put on its own new versions. Google Play forbids that, so "store" goes without the permission.
    flavorDimensions += "from"
    productFlavors {
        create("site") { dimension = "from" }
        create("store") { dimension = "from" }
    }

    // Packages bring small libraries for every kind of processor. Left in, a phone that this build is not for would take it and stop at the start.
    val built = (findProperty("target-platform") as String? ?: "android-arm,android-arm64,android-x64").split(",")
    for ((platform, abi) in mapOf("android-arm" to "armeabi-v7a", "android-arm64" to "arm64-v8a", "android-x64" to "x86_64", "android-x86" to "x86")) {
        if (platform !in built) packaging.jniLibs.excludes += "lib/$abi/**"
    }

    testOptions { unitTests.isReturnDefaultValues = true }

    // On GitHub the key comes from there (apps/pack/apk.sh).
    val key: String? = System.getenv("ANDROID_KEYSTORE")
    if (key != null) signingConfigs.create("site") {
        storeFile = file(key)
        storePassword = System.getenv("ANDROID_KEYSTORE_PASS")
        keyAlias = System.getenv("ANDROID_KEY_ALIAS")
        keyPassword = System.getenv("ANDROID_KEY_PASS")
    }

    buildTypes {
        release {
            // Builds on this computer have the debug key of .toolchain/home and are for trying only: a release has a key of its own, without which nobody can update.
            signingConfig = signingConfigs.getByName(if (key != null) "site" else "debug")
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

dependencies {
    val media3 = "1.9.5"
    implementation("androidx.media3:media3-exoplayer:$media3")
    implementation("androidx.media3:media3-exoplayer-hls:$media3")
    implementation("androidx.media3:media3-exoplayer-dash:$media3")
    implementation("androidx.media3:media3-datasource-okhttp:$media3")
    implementation("androidx.media3:media3-session:$media3")
    implementation("com.google.android.gms:play-services-wearable:19.0.0") // the watch: Watch.kt
    coreLibraryDesugaring("com.android.tools:desugar_jdk_libs:2.1.5")
    testImplementation("junit:junit:4.13.2")
}

flutter {
    source = "../.."
}
