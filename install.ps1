# Instalador do SDK MZ para Windows
# Uso:  powershell -ExecutionPolicy Bypass -File install.ps1
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $MyInvocation.MyCommand.Path

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Host "Rust nao encontrado. Instale primeiro em https://rustup.rs" -ForegroundColor Red
    exit 1
}

Write-Host "==> A compilar o MZ (release)..."
Push-Location $root
cargo build --release -p mz -p jogo
$code = $LASTEXITCODE
Pop-Location
if ($code -ne 0) { Write-Host "Falhou a compilacao." -ForegroundColor Red; exit 1 }

$home_mz = Join-Path $env:USERPROFILE ".mz"
$bin = Join-Path $home_mz "bin"
$ex = Join-Path $home_mz "examples"
New-Item -ItemType Directory -Force $bin, $ex | Out-Null
Copy-Item "$root\target\release\mz.exe" $bin -Force
Copy-Item "$root\target\release\cobra.exe" $bin -Force
Copy-Item "$root\mz\examples\*" $ex -Force

$path = [Environment]::GetEnvironmentVariable("Path", "User")
if (-not $path) { $path = "" }
if (-not (($path -split ";") -contains $bin)) {
    $new = if ($path) { "$path;$bin" } else { $bin }
    [Environment]::SetEnvironmentVariable("Path", $new, "User")
    Write-Host "Adicionado ao PATH: $bin  (abra um terminal novo)"
}

# Toolchain usada pelo modo nativo (mz run --nativo / projetos)
$tcFile = Join-Path $root "rust-toolchain.toml"
if (Test-Path $tcFile) {
    $m = Select-String -Path $tcFile -Pattern 'channel\s*=\s*"([^"]+)"' | Select-Object -First 1
    if ($m) {
        $tc = $m.Matches[0].Groups[1].Value
        [Environment]::SetEnvironmentVariable("MZ_TOOLCHAIN", $tc, "User")
        Write-Host "MZ_TOOLCHAIN = $tc"
    }
}

# Extensao do VS Code (.mz)
if (Get-Command code -ErrorAction SilentlyContinue) {
    Write-Host "==> A instalar a extensao MZ no VS Code..."
    & (Join-Path $root "vscode-mz\empacotar.ps1")
}

Write-Host ""
Write-Host "MZ instalado em $bin" -ForegroundColor Green
Write-Host "Experimente:  mz version"
Write-Host "              mz run $ex\ola.mz"
Write-Host "              cobra   (o jogo)"
