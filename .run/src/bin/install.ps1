param(
    [string]$Serial
)

$ErrorActionPreference = "Stop"

function Fail {
    param([string]$Message)
    [Console]::Error.WriteLine($Message)
    exit 1
}

$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../../..")).Path
$hostPackage = "com.catilgrass.slopovl"
$hostService = "com.catilgrass.slopovl/com.catilgrass.slopovl.SlopAccessibilityService"
$hostServiceShort = "com.catilgrass.slopovl/.SlopAccessibilityService"

if (-not (Get-Command adb -ErrorAction SilentlyContinue)) {
    Fail "adb was not found on PATH. Install the Android platform tools."
}

if (-not $Serial) {
    if ($env:ANDROID_SERIAL) {
        $Serial = $env:ANDROID_SERIAL
    } elseif ($env:ADB_SERIAL) {
        $Serial = $env:ADB_SERIAL
    }
}

if (-not $Serial) {
    $lines = @(& adb devices -l)
    if ($LASTEXITCODE -ne 0) {
        Fail "adb devices failed."
    }
    $phones = @()
    foreach ($line in $lines) {
        if ($line -notmatch 'WayDroid|waydroid|emulator-') {
            if ($line -match '^\s*(\S+)\s+device\b') {
                $phones += $Matches[1]
            }
        }
    }
    if ($phones.Count -eq 0) {
        [Console]::Error.WriteLine("No usable phone found. Connect it with USB debugging enabled.")
        [Console]::Error.WriteLine(($lines -join [Environment]::NewLine))
        exit 1
    }
    if ($phones.Count -gt 1) {
        [Console]::Error.WriteLine("Multiple phones found. Pass -Serial or set ANDROID_SERIAL.")
        [Console]::Error.WriteLine(($lines -join [Environment]::NewLine))
        exit 1
    }
    $Serial = $phones[0]
}

$state = ((& adb -s $Serial get-state) -join "").Trim()
if (($LASTEXITCODE -ne 0) -or ($state -ne "device")) {
    Fail "Phone $Serial is not ready."
}

$enabledServices = ((& adb -s $Serial shell settings get secure enabled_accessibility_services) -join "").Trim()
$accessibilityEnabled = ((& adb -s $Serial shell settings get secure accessibility_enabled) -join "").Trim()
$wasEnabled = $false
$sharesAccessibility = $false
if (($accessibilityEnabled -eq "1") -and $enabledServices -and ($enabledServices -ne "null")) {
    foreach ($service in ($enabledServices -split ":")) {
        # Android may persist the accessibility component with an abbreviated class name.
        if (($service -eq $hostService) -or ($service -eq $hostServiceShort)) {
            $wasEnabled = $true
        } elseif ($service.Trim().Length -gt 0) {
            $sharesAccessibility = $true
        }
    }
}

Write-Host "Building the host and sample debug APKs."
Push-Location -LiteralPath (Join-Path $root "app")
try {
    & .\gradlew.bat :host:assembleDebug :sample:assembleDebug
    $gradleExit = $LASTEXITCODE
} finally {
    Pop-Location
}
if ($gradleExit -ne 0) {
    Fail "Gradle failed with exit code $gradleExit."
}

$hostApk = Join-Path $root "app/host/build/outputs/apk/debug/host-debug.apk"
$sampleApk = Join-Path $root "app/sample/build/outputs/apk/debug/sample-debug.apk"
foreach ($apk in @($hostApk, $sampleApk)) {
    if (-not (Test-Path -LiteralPath $apk)) {
        Fail "Expected APK not found: $apk"
    }
}

Write-Host "Installing the debug APKs on $Serial."
& adb -s $Serial install -r $hostApk
if ($LASTEXITCODE -ne 0) {
    Fail "The host APK could not be installed."
}
& adb -s $Serial install -r $sampleApk
if ($LASTEXITCODE -ne 0) {
    Fail "The sample APK could not be installed."
}

if ($wasEnabled) {
    if (-not $sharesAccessibility) {
        Write-Host "Refreshing the overlay accessibility service."
        & adb -s $Serial shell settings delete secure enabled_accessibility_services | Out-Null
        if ($LASTEXITCODE -ne 0) {
            Fail "Could not refresh the overlay accessibility service."
        }
        & adb -s $Serial shell settings put secure accessibility_enabled 0 | Out-Null
        if ($LASTEXITCODE -ne 0) {
            Fail "Could not refresh the overlay accessibility service."
        }
        Start-Sleep -Seconds 1
        & adb -s $Serial shell settings put secure enabled_accessibility_services $hostService | Out-Null
        if ($LASTEXITCODE -ne 0) {
            Fail "Could not refresh the overlay accessibility service."
        }
        & adb -s $Serial shell settings put secure accessibility_enabled 1 | Out-Null
        if ($LASTEXITCODE -ne 0) {
            Fail "Could not refresh the overlay accessibility service."
        }
        Start-Sleep -Seconds 1
    } else {
        Write-Warning "The overlay service was enabled with other accessibility services, so its settings were left alone."
        Write-Warning "If the overlay does not start, toggle the host service in system accessibility settings."
    }
}

& adb -s $Serial shell am start -n "$hostPackage/.MainActivity" | Out-Null
if ($LASTEXITCODE -ne 0) {
    Write-Warning "The APKs were installed, but the host app could not be opened."
}

Write-Host "Installed the host and sample debug APKs on $Serial."
