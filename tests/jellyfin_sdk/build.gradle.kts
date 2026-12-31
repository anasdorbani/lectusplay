// Only for the test tests/library_sdk_test.py; the SDK (LGPL-3.0) is fetched for it and is in nothing we give out.
plugins { kotlin("jvm") version "2.4.21"; application }
dependencies {
    implementation("org.jellyfin.sdk:jellyfin-core-jvm:1.9.4")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.11.0")
    runtimeOnly("org.slf4j:slf4j-nop:2.0.17")
}
application { mainClass = "MainKt" }
providers.gradleProperty("out").orNull?.let { layout.buildDirectory = file(it) }
