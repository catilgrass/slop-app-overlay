import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    kotlin("jvm")
    `java-library`
}

val releaseVersion: String by rootProject.extra

group = "com.catilgrass.slopovl"
version = releaseVersion

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
        allWarningsAsErrors.set(true)
    }
    jvmToolchain(17)
}

java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

dependencies {
    implementation("org.yaml:snakeyaml:2.7")
    compileOnly("org.json:json:20261213")

    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20261213")
}

tasks.test {
    useJUnit()
    workingDir = rootProject.projectDir.parentFile
}
