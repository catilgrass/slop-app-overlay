$ErrorActionPreference = "Stop"

$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../../..")).Path

if ($args.Count -gt 0) {
    [Console]::Error.WriteLine("The editor task takes no arguments.")
    exit 2
}

if (Test-Path -LiteralPath (Join-Path $root "editor/Cargo.toml")) {
    $workspace = Join-Path $root "editor"
} else {
    $workspace = $root
}

Push-Location -LiteralPath $workspace
try {
    & cargo build -p slop-ovl
    if ($LASTEXITCODE -ne 0) {
        exit $LASTEXITCODE
    }
    & cargo run -p slop-editor
    $code = $LASTEXITCODE
} finally {
    Pop-Location
}

exit $code
