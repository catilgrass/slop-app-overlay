param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$Parts
)

$ErrorActionPreference = "Stop"

function Fail {
    param([string]$Message)
    [Console]::Error.WriteLine($Message)
    exit 1
}

$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../../..")).Path
$selected = @($Parts | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })

$exportAndroid = $false
$exportEditor = $false
if ($selected.Count -eq 0) {
    $exportAndroid = $true
    $exportEditor = $true
} else {
    foreach ($part in $selected) {
        switch ($part) {
            "android" { $exportAndroid = $true }
            "editor" { $exportEditor = $true }
            default {
                [Console]::Error.WriteLine("Unknown export part: $part")
                [Console]::Error.WriteLine("Usage: export.ps1 [android|editor]...")
                exit 2
            }
        }
    }
}

if ($exportAndroid) {
    foreach ($name in "ANDROID_KEYSTORE_FILE", "ANDROID_KEYSTORE_PASSWORD", "ANDROID_KEY_ALIAS", "ANDROID_KEY_PASSWORD") {
        if ([string]::IsNullOrEmpty([Environment]::GetEnvironmentVariable($name))) {
            Fail "Android export needs $name."
        }
    }

    $keystorePath = $env:ANDROID_KEYSTORE_FILE
    if (-not (Test-Path -LiteralPath $keystorePath -PathType Leaf)) {
        Fail "Android keystore file does not exist: $keystorePath"
    }
    $keystore = (Resolve-Path -LiteralPath $keystorePath).Path

    $apkDir = Join-Path $root "app\host\build\outputs\apk\release"
    # Signed and unsigned release APKs have different names; remove both so
    # this export cannot pick up an APK left by an earlier build.
    foreach ($name in "host-release.apk", "host-release-unsigned.apk") {
        $old = Join-Path $apkDir $name
        if (Test-Path -LiteralPath $old) {
            Remove-Item -LiteralPath $old -Force
        }
    }

    $gradleArguments = @(
        "--no-daemon",
        ":host:assembleRelease",
        "-Pandroid.injected.signing.store.file=$keystore",
        "-Pandroid.injected.signing.store.password=$env:ANDROID_KEYSTORE_PASSWORD",
        "-Pandroid.injected.signing.key.alias=$env:ANDROID_KEY_ALIAS",
        "-Pandroid.injected.signing.key.password=$env:ANDROID_KEY_PASSWORD"
    )

    [Console]::Error.WriteLine("Building the signed host release APK.")
    Push-Location -LiteralPath (Join-Path $root "app")
    try {
        & .\gradlew.bat @gradleArguments
        if ($LASTEXITCODE -ne 0) {
            exit $LASTEXITCODE
        }
    } finally {
        Pop-Location
    }

    $signed = Join-Path $apkDir "host-release.apk"
    if (-not (Test-Path -LiteralPath $signed -PathType Leaf)) {
        Fail "The release build did not produce a signed APK at $signed."
    }

    $build = Join-Path $root "build"
    New-Item -ItemType Directory -Force -Path $build | Out-Null
    $apk = Join-Path $build "slop-host.apk"
    Copy-Item -LiteralPath $signed -Destination $apk -Force
    Write-Output $apk
}

if ($exportEditor) {
    $release = Join-Path $root "editor\target\release"

    [Console]::Error.WriteLine("Building the Rust release binaries.")
    Push-Location -LiteralPath (Join-Path $root "editor")
    try {
        & cargo build --release --locked -p slop-editor -p slop-cli -p slop-ovl
        if ($LASTEXITCODE -ne 0) {
            exit $LASTEXITCODE
        }
    } finally {
        Pop-Location
    }

    $build = Join-Path $root "build"
    New-Item -ItemType Directory -Force -Path $build | Out-Null
    $stage = Join-Path $env:TEMP ("slop-export-" + [Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $stage | Out-Null
    try {
        foreach ($name in "slop-editor.exe", "slop-ovl.exe", "slop.exe") {
            Copy-Item -LiteralPath (Join-Path $release $name) -Destination (Join-Path $stage $name) -Force
        }
        $archive = Join-Path $build "slop-editor-windows.zip"
        Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $archive -Force
        Write-Output $archive
    } finally {
        Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
    }
}
