param(
  [string]$Base = 'http://localhost:8099',
  [string]$Dest = 'D:\Downloads\gt-launcher-win',
  [switch]$Run
)
$ErrorActionPreference = 'Stop'
$zip = Join-Path $env:TEMP 'gt-launcher-win.zip'
$extract = Join-Path $env:TEMP 'gt-launcher-extract'

Write-Host '체크섬을 받는 중...'
$hashFile = Join-Path $env:TEMP 'gt-launcher-win.zip.sha256'
Invoke-WebRequest -Uri "$Base/gt-launcher-win.zip.sha256" -OutFile $hashFile -UseBasicParsing
$expected = ((Get-Content -Path $hashFile -Raw).Trim() -split '\s+')[0].ToLower()
Remove-Item -Path $hashFile -Force

Write-Host '빌드를 받는 중...'
Invoke-WebRequest -Uri "$Base/gt-launcher-win.zip" -OutFile $zip -UseBasicParsing
$actual = (Get-FileHash -Path $zip -Algorithm SHA256).Hash.ToLower()
if ($actual -ne $expected) {
  throw "체크섬이 맞지 않습니다. 받은 파일을 쓰지 않습니다. 기대값 $expected, 실제값 $actual"
}

$running = Get-Process -Name 'gt-launcher' -ErrorAction SilentlyContinue
if ($running) {
  Write-Host '실행 중인 런처를 종료합니다.'
  $running | Stop-Process -Force
  Start-Sleep -Seconds 1
}

if (Test-Path $extract) { Remove-Item -Path $extract -Recurse -Force }
Expand-Archive -Path $zip -DestinationPath $extract -Force
New-Item -ItemType Directory -Path $Dest -Force | Out-Null
Get-ChildItem -Path (Join-Path $extract 'gt-launcher-win') -File | Copy-Item -Destination $Dest -Force
Remove-Item -Path $extract -Recurse -Force
Remove-Item -Path $zip -Force

Write-Host "완료: $Dest"
if ($Run) { Start-Process -FilePath (Join-Path $Dest 'gt-launcher.exe') }
