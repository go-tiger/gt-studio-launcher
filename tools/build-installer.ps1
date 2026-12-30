param(
    [string]$ApiBase = 'https://studio.api.gotiger.dev'
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Set-Location $root

function Refresh-Path {
    $machine = [Environment]::GetEnvironmentVariable('Path', 'Machine')
    $user = [Environment]::GetEnvironmentVariable('Path', 'User')
    $env:Path = "$machine;$user;$env:USERPROFILE\.cargo\bin"
}

function Has-Command($name) {
    return [bool](Get-Command $name -ErrorAction SilentlyContinue)
}

function Step($text) {
    Write-Host ''
    Write-Host "== $text" -ForegroundColor Cyan
}

Refresh-Path

Step '소스 확인'
$confPath = Join-Path $root 'src-tauri\tauri.conf.json'
if (-not (Test-Path $confPath)) { throw "src-tauri\tauri.conf.json 이 없습니다. 폴더 위치가 맞는지 확인해 주세요: $root" }
$conf = Get-Content $confPath -Raw -Encoding UTF8
if ($conf -notmatch 'GT Studio Launcher' -or $conf -notmatch '"updater"') {
    throw '소스가 오래된 것 같습니다(제품 이름과 업데이터 설정이 없음). 최신 소스를 다시 받아 주세요.'
}
Write-Host "소스 폴더: $root"

Step '필요한 도구 확인'

if (-not (Has-Command 'winget')) { throw 'winget 이 없습니다. Microsoft Store 에서 App Installer 를 설치하거나 도구를 직접 설치해 주세요.' }

if (-not (Has-Command 'node')) {
    Write-Host 'Node.js 를 설치합니다.'
    winget install --id OpenJS.NodeJS.LTS -e --accept-source-agreements --accept-package-agreements
    Refresh-Path
}
$nodeVersion = [version]((node --version).TrimStart('v'))
if ($nodeVersion -lt [version]'22.12.0') {
    throw "Node.js $nodeVersion 은 너무 낮습니다. 22.12 이상으로 올려 주세요."
}
Write-Host "Node.js $nodeVersion"

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$hasBuildTools = $false
if (Test-Path $vswhere) {
    $found = & $vswhere -products '*' -requires 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64' -property installationPath
    $hasBuildTools = [bool]$found
}
if (-not $hasBuildTools) {
    Write-Host 'Visual Studio 빌드 도구(C++)를 설치합니다. 몇 GB 이고 10분 이상 걸릴 수 있습니다.'
    winget install --id Microsoft.VisualStudio.2022.BuildTools -e --accept-source-agreements --accept-package-agreements --override '--passive --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended'
    Refresh-Path
} else {
    Write-Host 'Visual Studio 빌드 도구(C++) 확인됨'
}

if (-not (Has-Command 'cargo')) {
    Write-Host 'Rust 를 설치합니다.'
    winget install --id Rustlang.Rustup -e --accept-source-agreements --accept-package-agreements
    Refresh-Path
}
if (-not (Has-Command 'rustup')) { throw 'rustup 을 찾지 못했습니다. 새 PowerShell 창에서 다시 실행해 주세요.' }
rustup update stable-x86_64-pc-windows-msvc
rustup default stable-x86_64-pc-windows-msvc
Write-Host (cargo --version)

Step '화면 빌드'
npm --prefix ui ci
if ($LASTEXITCODE -ne 0) { throw 'npm ci 가 실패했습니다.' }
npm --prefix ui run build
if ($LASTEXITCODE -ne 0) { throw '화면 빌드가 실패했습니다.' }

Step '설치 파일 빌드'
$env:CARGO_TARGET_DIR = Join-Path $root 'target-msvc'
$env:GT_LAUNCHER_API_BASE = $ApiBase
Write-Host "기본 서버 주소: $ApiBase"
$overridePath = Join-Path $env:TEMP 'gt-launcher-no-updater-artifacts.json'
'{"bundle":{"createUpdaterArtifacts":false}}' | Set-Content -Path $overridePath -Encoding ASCII
$tauri = Join-Path $root 'ui\node_modules\.bin\tauri.cmd'
& $tauri build --bundles nsis --config $overridePath
if ($LASTEXITCODE -ne 0) { throw '설치 파일 빌드가 실패했습니다.' }

Step '결과'
$installer = Get-ChildItem -Path (Join-Path $env:CARGO_TARGET_DIR 'release\bundle\nsis') -Filter '*-setup.exe' | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $installer) { throw '설치 파일을 찾지 못했습니다.' }
$outDir = Join-Path $root 'dist'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
Copy-Item $installer.FullName (Join-Path $outDir $installer.Name) -Force
$hash = (Get-FileHash -Algorithm SHA256 $installer.FullName).Hash.ToLower()
Write-Host "설치 파일: $(Join-Path $outDir $installer.Name)"
Write-Host "크기: $([math]::Round($installer.Length / 1MB, 1)) MB"
Write-Host "SHA-256: $hash"
