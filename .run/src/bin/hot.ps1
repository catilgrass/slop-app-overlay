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

& adb -s $Serial shell run-as $hostPackage true | Out-Null
if ($LASTEXITCODE -ne 0) {
    Fail "The debug host is not installed on $Serial. Run the install task first."
}

$stage = "/data/local/tmp/slop-hot-$PID"
try {
    & adb -s $Serial shell rm -rf $stage | Out-Null
    & adb -s $Serial shell mkdir -p $stage | Out-Null
    if ($LASTEXITCODE -ne 0) {
        throw "Could not create the temporary module directory."
    }

    $synced = 0
    $moduleRoot = Join-Path $root "modules"
    $modules = @(Get-ChildItem -LiteralPath $moduleRoot -Directory -ErrorAction SilentlyContinue)
    foreach ($module in $modules) {
        $yaml = Join-Path $module.FullName "module.yaml"
        $xml = Join-Path $module.FullName "ui.xml"
        if ((-not (Test-Path -LiteralPath $yaml)) -or (-not (Test-Path -LiteralPath $xml))) {
            Write-Warning "Skipping $($module.Name): module.yaml and ui.xml are both required."
            continue
        }
        $id = $module.Name
        & adb -s $Serial shell "mkdir -p $stage/$id" | Out-Null
        if ($LASTEXITCODE -ne 0) {
            throw "Could not stage module $id."
        }
        $files = @("module.yaml", "ui.xml")
        if (Test-Path -LiteralPath (Join-Path $module.FullName "icon.png")) {
            $files += "icon.png"
        }
        foreach ($file in $files) {
            $local = Join-Path $module.FullName $file
            & adb -s $Serial push $local "$stage/$id/$file" | Out-Null
            if ($LASTEXITCODE -ne 0) {
                throw "Could not push module file $id/$file."
            }
        }
        $remote = "run-as $hostPackage sh -c 'mkdir -p files/modules/$id && cp $stage/$id/* files/modules/$id/ && echo enabled > files/modules/$id/enabled'"
        & adb -s $Serial shell $remote | Out-Null
        if ($LASTEXITCODE -ne 0) {
            throw "Could not install module $id."
        }
        Write-Host "Synced $id."
        $synced++
    }

    if ($synced -eq 0) {
        Write-Warning "No modules found under $moduleRoot."
    }
    & adb -s $Serial shell am start -n "$hostPackage/.MainActivity" | Out-Null
    if ($LASTEXITCODE -ne 0) {
        Write-Warning "The modules were synced, but the host app could not be opened."
    }
    Write-Host "Synced $synced module(s) to $Serial."
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 1
} finally {
    & adb -s $Serial shell rm -rf $stage | Out-Null
}
