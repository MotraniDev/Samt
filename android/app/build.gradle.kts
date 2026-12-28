import javax.inject.Inject
import org.gradle.process.ExecOperations

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
}

/** The repository: the Rust workspace and the desktop assets live next to `android/`. */
val repo: File = rootDir.parentFile
val cargoWorkspace = File(repo, "rust")
val appAbis = listOf("arm64-v8a", "armeabi-v7a", "x86_64")

android {
    namespace = "com.motranisoft.samt"
    compileSdk = 35
    ndkVersion = "27.3.13750724"

    defaultConfig {
        applicationId = "com.motranisoft.samt"
        minSdk = 26
        targetSdk = 35
        versionCode = 2
        versionName = "0.2.0"
        ndk { abiFilters += appAbis }
        resourceConfigurations += listOf("ar", "en", "fr")
    }

    // A release is signed only when the key is given in the environment; no key is in git.
    val keystore = System.getenv("SAMT_KEYSTORE")
    if (keystore != null) {
        signingConfigs.create("release") {
            storeFile = File(keystore)
            storePassword = System.getenv("SAMT_KEYSTORE_PASSWORD")
            keyAlias = System.getenv("SAMT_KEY_ALIAS")
            keyPassword = System.getenv("SAMT_KEY_PASSWORD")
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.findByName("release")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions { jvmTarget = "17" }

    // The app switches language itself, so a Play bundle must carry all three.
    bundle { language { enableSplit = false } }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    lint {
        warningsAsErrors = false
        abortOnError = true
        // Versions are pinned on purpose.
        disable += listOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion", "OldTargetApi")
    }

    testOptions {
        unitTests.all {
            // The unit tests call the real Rust bridge, built for this computer.
            it.systemProperty("java.library.path", File(cargoWorkspace, "target/debug").absolutePath)
        }
    }
}

/** Builds `samt-android` for every ABI into a `jniLibs` directory. */
abstract class CargoNdkTask @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    @get:Input abstract val abis: ListProperty<String>
    @get:Input abstract val minSdk: Property<Int>
    /** Cargo features of the library, such as the sample data of debug builds. */
    @get:Input abstract val features: ListProperty<String>
    /** Where cargo builds. A build with features keeps its own, so no other can ship it. */
    @get:Input abstract val targetDir: Property<String>
    @get:Internal abstract val rustDir: DirectoryProperty
    @get:Internal abstract val ndkDir: DirectoryProperty
    @get:OutputDirectory abstract val outputDir: DirectoryProperty

    @TaskAction
    fun build() {
        val targets = abis.get().flatMap { listOf("-t", it) }
        exec.exec {
            workingDir = rustDir.get().asFile
            environment("ANDROID_NDK_HOME", ndkDir.get().asFile.absolutePath)
            environment("CARGO_TARGET_DIR", targetDir.get())
            commandLine(
                listOf("cargo", "ndk") + targets +
                    listOf("--platform", minSdk.get().toString(), "-o", outputDir.get().asFile.absolutePath) +
                    listOf("build", "--release", "--locked", "-p", "samt-android") +
                    features.get().flatMap { listOf("--features", it) },
            )
        }
    }
}

/** Copies files of the desktop app into generated resources, so git holds them once. */
abstract class CopyDesktopFiles @Inject constructor(private val files: FileSystemOperations) : DefaultTask() {
    @get:InputFiles abstract val sources: ConfigurableFileCollection

    /** The folder under the output, such as `font`. */
    @get:Input abstract val folder: Property<String>

    /** Source file name to the name in the app. */
    @get:Input abstract val names: MapProperty<String, String>
    @get:OutputDirectory abstract val outputDir: DirectoryProperty

    @TaskAction
    fun copy() {
        val wanted = names.get()
        files.sync {
            from(sources)
            into(outputDir.get().dir(folder.get()))
            eachFile { name = wanted.getValue(name) }
        }
    }
}

val fontsDir = File(repo, "src/Samt.App/Assets/Fonts")
val fonts = mapOf(
    "Cairo/Cairo-arabic-400.ttf" to "cairo_arabic_400.ttf",
    "Cairo/Cairo-arabic-600.ttf" to "cairo_arabic_600.ttf",
    "Cairo/Cairo-arabic-700.ttf" to "cairo_arabic_700.ttf",
    "Cairo/Cairo-latin-400.ttf" to "cairo_latin_400.ttf",
    "Cairo/Cairo-latin-600.ttf" to "cairo_latin_600.ttf",
    "Cairo/Cairo-latin-700.ttf" to "cairo_latin_700.ttf",
    "Amiri/Amiri-Regular.ttf" to "amiri_regular.ttf",
    "Amiri/Amiri-Bold.ttf" to "amiri_bold.ttf",
    "NotoNaskhArabic/NotoNaskhArabic-Regular.ttf" to "noto_naskh_regular.ttf",
    "NotoNaskhArabic/NotoNaskhArabic-Bold.ttf" to "noto_naskh_bold.ttf",
)
val fontLicenses = listOf("LICENSE-Cairo.txt", "LICENSE-Amiri.txt", "LICENSE-NotoNaskhArabic.txt")

val copyFonts = tasks.register<CopyDesktopFiles>("copyFonts") {
    sources.from(fonts.keys.map { File(fontsDir, it) })
    folder.set("font")
    names.set(fonts.mapKeys { File(it.key).name })
}
val copyFontLicenses = tasks.register<CopyDesktopFiles>("copyFontLicenses") {
    sources.from(fontLicenses.map { File(fontsDir, it) })
    folder.set("licenses")
    names.set(fontLicenses.associateWith { it })
}

// The recordings are for the user's own tests: see the warning in their SOURCES.md.
val audioDir = File(repo, "src/Samt.App/Assets/Audio/library")
val audio = mapOf(
    "adhan-alaqsa.mp3" to "adhan-alaqsa.mp3",
    "adhan-egypt.mp3" to "adhan-egypt.mp3",
    "adhan-abdul-basit.mp3" to "adhan-abdul-basit.mp3",
    "adhan-abdul-ghaffar.mp3" to "adhan-abdul-ghaffar.mp3",
    "adhan-abdul-hakam.mp3" to "adhan-abdul-hakam.mp3",
    // Named after its sound id.
    "Haya-ALA-SALAT.mp3" to "phrase-hayya-alas-salah.mp3",
)
val copyAudio = tasks.register<CopyDesktopFiles>("copyAudio") {
    sources.from(audio.keys.map { File(audioDir, it) })
    folder.set("audio")
    names.set(audio)
}

/** Builds the offline help pages of `android/help/` into the assets, one file per language. */
abstract class BuildHelpTask @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    @get:InputFiles abstract val sources: ConfigurableFileCollection
    @get:Internal abstract val script: RegularFileProperty
    @get:Internal abstract val helpDir: DirectoryProperty
    @get:OutputDirectory abstract val outputDir: DirectoryProperty

    @TaskAction
    fun build() {
        exec.exec {
            commandLine(
                "python3", "-I", script.get().asFile.absolutePath, "build",
                helpDir.get().asFile.absolutePath, outputDir.get().dir("help").asFile.absolutePath,
            )
        }
        // Pages for a desktop's opener, which Android does not use.
        outputDir.get().dir("help/open").asFile.deleteRecursively()
    }
}

val buildHelp = tasks.register<BuildHelpTask>("buildHelp") {
    val help = rootProject.layout.projectDirectory.dir("help")
    val tool = rootProject.layout.projectDirectory.file("scripts/help.py")
    sources.from(help, tool)
    helpDir.set(help)
    script.set(tool)
}

androidComponents {
    onVariants { variant ->
        val name = variant.name.replaceFirstChar(Char::uppercase)
        val cargo = tasks.register<CargoNdkTask>("cargoNdk$name") {
            this.abis.set(appAbis)
            minSdk.set(26)
            // Debug builds may seed a sample history; a release does not contain the code.
            val sample = variant.buildType == "debug"
            features.set(if (sample) listOf("sample-data") else emptyList())
            targetDir.set(File(cargoWorkspace, if (sample) "target/android-debug" else "target").absolutePath)
            this.rustDir.set(cargoWorkspace)
            ndkDir.set(sdkComponents.sdkDirectory.map { it.dir("ndk/27.3.13750724") })
            // Cargo knows what changed; Gradle does not see the Rust sources.
            outputs.upToDateWhen { false }
        }
        variant.sources.jniLibs?.addGeneratedSourceDirectory(cargo, CargoNdkTask::outputDir)
        variant.sources.res?.addGeneratedSourceDirectory(copyFonts, CopyDesktopFiles::outputDir)
        variant.sources.assets?.addGeneratedSourceDirectory(copyFontLicenses, CopyDesktopFiles::outputDir)
        variant.sources.assets?.addGeneratedSourceDirectory(copyAudio, CopyDesktopFiles::outputDir)
        variant.sources.assets?.addGeneratedSourceDirectory(buildHelp, BuildHelpTask::outputDir)
    }
}

/** The bridge for this computer, which the unit tests load. */
val cargoHost = tasks.register<Exec>("cargoHost") {
    workingDir = cargoWorkspace
    commandLine("cargo", "build", "--locked", "-p", "samt-android")
}
tasks.withType<Test>().configureEach { dependsOn(cargoHost) }

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.appcompat)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.navigation.compose)
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.ui)
    implementation(libs.androidx.material3)
    implementation(libs.kotlinx.coroutines.android)

    testImplementation(libs.junit)
    // The android.jar of unit tests has org.json as empty stubs.
    testImplementation(libs.org.json)
}
