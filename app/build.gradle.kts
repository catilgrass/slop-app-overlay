plugins {
    id("com.android.application") version "8.13.2" apply false
    id("org.jetbrains.kotlin.android") version "2.2.21" apply false
    id("org.jetbrains.kotlin.jvm") version "2.2.21" apply false
}

val releaseVersion = rootProject.file("../version.txt").readText().trim()
val releaseParts = releaseVersion.substringBefore('-').split('.')
require(releaseParts.size == 3) { "version.txt must contain MAJOR.MINOR.PATCH" }
val releaseVersionCode =
    releaseParts[0].toInt() * 10000 + releaseParts[1].toInt() * 100 + releaseParts[2].toInt()

extra["releaseVersion"] = releaseVersion
extra["releaseVersionCode"] = releaseVersionCode
