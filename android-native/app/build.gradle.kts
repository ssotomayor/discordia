import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
}

val client: File = rootDir.resolve("../client").normalize()

val appVersionCode: Int = providers.gradleProperty("versionCode").orNull?.let { raw ->
    raw.takeIf { Regex("[0-9]+").matches(it) }?.toLongOrNull()?.takeIf { it in 1..2_100_000_000L }?.toInt()
        ?: throw GradleException("Invalid Android version code: $raw")
} ?: 1
val appVersionName: String = providers.gradleProperty("versionName").orNull?.takeIf { it.isNotBlank() } ?: "0.1.0-dev"

android {
    namespace = "com.discordia.app"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.discordia.app"
        minSdk = 26
        targetSdk = 34
        versionCode = appVersionCode
        versionName = appVersionName
    }

    buildTypes {
        debug {
            applicationIdSuffix = ".debug"
        }
        release {
            isMinifyEnabled = false
        }
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    sourceSets {
        getByName("main") {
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

// The shared splash and launcher name `discordia_logo`, which build-android.py makes from this icon.
androidComponents {
    onVariants { variant ->
        val task = tasks.register<BrandingLogo>("${variant.name}BrandingLogo") {
            logo.set(client.resolve("assets/icon-1024.png"))
        }
        variant.sources.res?.addGeneratedSourceDirectory(task, BrandingLogo::outputDir)
    }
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

    testImplementation(libs.junit)
}
