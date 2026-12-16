$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$dir = "dist/Matr-windows"
New-Item -ItemType Directory -Path "$dir/assets" -Force | Out-Null
Copy-Item target/release/matr.exe "$dir/matr.exe" -Force
Copy-Item README.md,NOTICE.txt $dir -Force
Copy-Item assets/matr.ico,assets/matr.png,assets/rain-mask.matr,assets/realistic-mask.matr,assets/rain.wav,assets/storm-natural.wav "$dir/assets" -Force
Compress-Archive -Path $dir -DestinationPath dist/Matr-windows.zip -Force

