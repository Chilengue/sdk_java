# Gera mz-lang-0.1.0.vsix (sem precisar de npm/vsce) e instala no VS Code.
# Uso: powershell -ExecutionPolicy Bypass -File vscode-mz\empacotar.ps1 [-NaoInstalar]
param([switch]$NaoInstalar)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem

$dir = Split-Path -Parent $MyInvocation.MyCommand.Path
$pkg = Get-Content (Join-Path $dir "package.json") -Raw | ConvertFrom-Json
$vsix = Join-Path $dir ("{0}-{1}.vsix" -f $pkg.name, $pkg.version)
if (Test-Path $vsix) { Remove-Item $vsix -Force }

$manifest = @"
<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011" xmlns:d="http://schemas.microsoft.com/developer/vsx-schema-design/2011">
  <Metadata>
    <Identity Language="en-US" Id="$($pkg.name)" Version="$($pkg.version)" Publisher="$($pkg.publisher)" />
    <DisplayName>$($pkg.displayName)</DisplayName>
    <Description xml:space="preserve">$($pkg.description)</Description>
    <Categories>Programming Languages,Snippets</Categories>
    <GalleryFlags>Public</GalleryFlags>
    <Properties>
      <Property Id="Microsoft.VisualStudio.Code.Engine" Value="$($pkg.engines.vscode)" />
    </Properties>
  </Metadata>
  <Installation>
    <InstallationTarget Id="Microsoft.VisualStudio.Code" />
  </Installation>
  <Dependencies />
  <Assets>
    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true" />
  </Assets>
</PackageManifest>
"@
$types = '<?xml version="1.0" encoding="utf-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension=".json" ContentType="application/json" /><Default Extension=".js" ContentType="application/javascript" /><Default Extension=".md" ContentType="text/markdown" /><Default Extension=".vsixmanifest" ContentType="text/xml" /></Types>'

$files = @("package.json", "extension.js", "language-configuration.json", "README.md",
           "syntaxes/mz.tmLanguage.json", "snippets/mz.json")

$zip = [System.IO.Compression.ZipFile]::Open($vsix, "Create")
try {
    foreach ($pair in @(@("extension.vsixmanifest", $manifest), @("[Content_Types].xml", $types))) {
        $e = $zip.CreateEntry($pair[0])
        $w = New-Object System.IO.StreamWriter($e.Open(), (New-Object System.Text.UTF8Encoding($false)))
        $w.Write($pair[1]); $w.Close()
    }
    foreach ($f in $files) {
        $src = Join-Path $dir ($f -replace "/", "\")
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $src, "extension/$f") | Out-Null
    }
} finally { $zip.Dispose() }
Write-Host "Gerado: $vsix"

if (-not $NaoInstalar) {
    if (Get-Command code -ErrorAction SilentlyContinue) {
        code --install-extension $vsix --force
        Write-Host "Extensao instalada. Recarregue o VS Code (Ctrl+Shift+P > 'Reload Window')."
    } else {
        Write-Host "Comando 'code' nao encontrado. Instale manualmente: Extensoes > ... > Install from VSIX"
    }
}
