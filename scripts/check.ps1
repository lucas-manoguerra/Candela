$ErrorActionPreference = "Stop"

function Invoke-CargoCheck {
    param([string[]]$Arguments)
    & cargo @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw ("Cargo command failed with exit code " + $LASTEXITCODE + ": cargo " + ($Arguments -join ' '))
    }
}

Invoke-CargoCheck @("fmt", "--all", "--", "--check")
Invoke-CargoCheck @("check", "--workspace", "--all-targets", "--all-features", "--locked")
Invoke-CargoCheck @("clippy", "--workspace", "--all-targets", "--all-features", "--locked", "--", "-D", "warnings")
Invoke-CargoCheck @("deny", "check")
Invoke-CargoCheck @("test", "--workspace", "--all-features", "--locked")

$previousRustdocFlags = $env:RUSTDOCFLAGS
try {
    $env:RUSTDOCFLAGS = "-D warnings"
    Invoke-CargoCheck @("doc", "--workspace", "--all-features", "--no-deps", "--locked")
}
finally {
    $env:RUSTDOCFLAGS = $previousRustdocFlags
}

Invoke-CargoCheck @("package", "--allow-dirty", "--locked")