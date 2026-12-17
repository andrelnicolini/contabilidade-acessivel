# Compila tudo que o instalador leva; o cargo-packager chama antes de montar o .exe.
# Versão web (app/web/pkg) + app do PC e servidor em target/release.
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)

wasm-pack build app --release --target web --out-dir web/pkg
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

cargo build --release -p app -p server
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
