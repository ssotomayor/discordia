import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
}

val client: File = rootDir.resolve("../client").normalize()

// `tools/build-core.sh` writes the core's Kotlin bindings here, its library to jniLibs and WebRTC's
// Java half to libs; none is committed.
val coreBindings: File = projectDir.resolve("build/generated/uniffi/kotlin")
val webrtcJar: File = projectDir.resolve("libs/libwebrtc.jar")

val appVersionCode: Int = providers.gradleProperty("versionCode").orNull?.let { raw ->
    raw.takeIf { Regex("[0-9]+").matches(it) }?.toLongOrNull()?.takeIf { it in 1..2_100_000_000L }?.toInt()
        ?: throw GradleException("Invalid Android version code: $raw")
} ?: 1
val appVersionName: String = providers.gradleProperty("versionName").orNull?.takeIf { it.isNotBlank() } ?: "0.1.0-dev"

fun setting(name: String): String =
    (providers.environmentVariable(name).orNull ?: providers.gradleProperty(name).orNull)?.trim().orEmpty()

// Firebase finds these by resource name, which the google-services plugin would write from a JSON
// file we do not ship. Without all four Firebase stays uninitialised and push reports unavailable.
fun firebase(appId: String): Map<String, String>? {
    val values = linkedMapOf(
        "google_app_id" to setting(appId),
        "google_api_key" to setting("FIREBASE_API_KEY"),
        "gcm_defaultSenderId" to setting("FIREBASE_SENDER_ID"),
        "project_id" to setting("FIREBASE_PROJECT_ID"),
    )
    if (values.values.any { it.isEmpty() }) return null
    values.forEach { (name, value) ->
        if (!Regex("[A-Za-z0-9:._-]+").matches(value)) throw GradleException("Invalid Firebase value for $name")
    }
    return values
}
val firebaseRelease = firebase("FIREBASE_APP_ID")
// Google matches an app by package and app id; `.debug` under the release id would get no token.
val firebaseDebug = firebase("FIREBASE_APP_ID_DEBUG") ?: firebaseRelease?.let { mapOf("google_app_id" to "") }

android {
    namespace = "com.discordia.app"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.discordia.app"
        minSdk = 26
        targetSdk = 34
        versionCode = appVersionCode
        versionName = appVersionName
        ndk {
            // The only ABI the core is built for, as the Dioxus APK.
            abiFilters += "arm64-v8a"
        }
    }

    buildTypes {
        debug {
            applicationIdSuffix = ".debug"
            firebaseDebug?.forEach { (name, value) -> resValue("string", name, value) }
        }
        release {
            isMinifyEnabled = false
            firebaseRelease?.forEach { (name, value) -> resValue("string", name, value) }
        }
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    packaging {
        jniLibs {
            // The updater downloads the whole APK each time: stored, the core alone is 114 MB of it;
            // deflated it is about a third, at the cost of the copy Android unpacks on install.
            useLegacyPackaging = true
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    sourceSets {
        getByName("main") {
            java.srcDir(coreBindings)
            res.srcDirs(client.resolve("android/res"))
            assets.srcDirs(client.resolve("locales"))
        }
        getByName("debug") {
            res.srcDirs(client.resolve("android/debug/res"))
        }
        getByName("test") {
            resources.srcDirs(client.resolve("locales"))
        }
    }

    testOptions {
        // The vault test reaches `Os.chmod`, whose stub would otherwise throw.
        unitTests.isReturnDefaultValues = true
    }

    lint {
        lintConfig = file("lint.xml")
        // targetSdk stays the Dioxus build's until cutover (#566); raising it changes runtime behaviour.
        disable += "ExpiredTargetSdkVersion"
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

abstract class BrandingLogo : DefaultTask() {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val logo: RegularFileProperty

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun copy() {
        val target = outputDir.get().dir("drawable-nodpi").file("discordia_logo.png").asFile
        target.parentFile.mkdirs()
        logo.get().asFile.copyTo(target, overwrite = true)
    }
}

abstract class GlobeLand : DefaultTask() {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val land: RegularFileProperty

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun copy() {
        land.get().asFile.copyTo(outputDir.get().file("globe-land.bin").asFile, overwrite = true)
    }
}

// The shared splash and launcher name `discordia_logo`, which build-android.py makes from this icon.
androidComponents {
    onVariants { variant ->
        val task = tasks.register<BrandingLogo>("${variant.name}BrandingLogo") {
            logo.set(client.resolve("assets/icon-1024.png"))
        }
        variant.sources.res?.addGeneratedSourceDirectory(task, BrandingLogo::outputDir)
        // Only the globe's mask: the rest of client/assets is the WebView's.
        val globe = tasks.register<GlobeLand>("${variant.name}GlobeLand") {
            land.set(client.resolve("assets/globe-land.bin"))
        }
        variant.sources.assets?.addGeneratedSourceDirectory(globe, GlobeLand::outputDir)
    }
}

tasks.withType<Test>().configureEach {
    systemProperty("discordia.globeLand", client.resolve("assets/globe-land.bin").path)
}

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.foundation)
    implementation(libs.compose.material3)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.appcompat)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.kotlinx.coroutines.android)
    implementation(libs.kotlinx.serialization.json)
    implementation(libs.play.services.auth)
    implementation(libs.firebase.messaging)
    implementation("net.java.dev.jna:jna:${libs.versions.jna.get()}@aar")
    // The core's JNI natives and WebRTC's Java classes must match the same webrtc-sys build.
    implementation(files(webrtcJar))
    implementation(libs.coil.compose)
    implementation(libs.coil.gif)

    testImplementation(libs.junit)
}

// Without the jar the APK builds and every voice call fails at run time instead.
tasks.named("preBuild") {
    val jar = webrtcJar
    doFirst {
        if (!jar.isFile) throw GradleException("Missing $jar: run android-native/tools/build-core.sh first")
    }
}
