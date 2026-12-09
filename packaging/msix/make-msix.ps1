<#
  Makes the Microsoft Store package (MSIX) of Arduino Repair Tool from the release EXE.

  The programmer tools and firmware are compiled into the EXE and unpacked at run time to
  the user's app data folder, so the package holds only the EXE, the manifest and the logos.
  WebView2 is not packaged: it is part of Windows 11 and of current Windows 10.

  Usage (normally through build-msix.bat in the project root):
    powershell -ExecutionPolicy Bypass -File packaging\msix\make-msix.ps1
    powershell -ExecutionPolicy Bypass -File packaging\msix\make-msix.ps1 -TestSign

  Output: Release\ArduinoRepairTool_<version>_Store.msix (unsigned, for Partner Center).
  With -TestSign also Release\ArduinoRepairTool_<version>_Test.msix, signed with a
  self-signed certificate whose subject equals the Store publisher, for testing on this PC.
#>
param(
  [string]$Exe = "",
  [switch]$TestSign
)
$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..\..")
$here = $PSScriptRoot
$publisher = "CN=E5EAB892-17BA-4AC0-A205-3AE9F2BA13DD"

function Fail($msg) { Write-Host ""; Write-Host "ERROR: $msg" -ForegroundColor Red; exit 1 }

# Version from tauri.conf.json, as four parts for MSIX (0.2.1 -> 0.2.1.0).
$conf = Get-Content (Join-Path $root "src-tauri\tauri.conf.json") -Raw | ConvertFrom-Json
$ver = [string]$conf.version
if ($ver -notmatch '^\d+\.\d+\.\d+$') { Fail "Version '$ver' in tauri.conf.json is not like 1.2.3." }
$ver4 = "$ver.0"

if (-not $Exe) { $Exe = Join-Path $root "src-tauri\target\release\arduino-repair-tool.exe" }
if (-not (Test-Path $Exe)) { Fail "The release EXE is missing: $Exe. Run build-msix.bat (it builds it first)." }

# Windows SDK tools (makeappx, signtool): the newest x64 version installed.
function Find-SdkTool($name) {
  $kits = Join-Path ${env:ProgramFiles(x86)} "Windows Kits\10\bin"
  if (-not (Test-Path $kits)) { return $null }
  Get-ChildItem $kits -Directory | Where-Object { $_.Name -match '^\d+\.' } |
    Sort-Object { [version]$_.Name } -Descending |
    ForEach-Object { Join-Path $_.FullName "x64\$name" } |
    Where-Object { Test-Path $_ } | Select-Object -First 1
}
$makeappx = Find-SdkTool "makeappx.exe"
if (-not $makeappx) { Fail "makeappx.exe was not found. Install the Windows 10/11 SDK (Visual Studio Installer > Individual components > Windows SDK)." }

# Package layout.
$layout = Join-Path $root "src-tauri\target\msix-layout"
if (Test-Path $layout) { Remove-Item $layout -Recurse -Force }
New-Item -ItemType Directory -Path (Join-Path $layout "Assets") | Out-Null
Copy-Item $Exe (Join-Path $layout "ArduinoRepairTool.exe")
Copy-Item (Join-Path $here "Assets\*.png") (Join-Path $layout "Assets")
(Get-Content (Join-Path $here "AppxManifest.template.xml") -Raw).Replace("{{VERSION}}", $ver4) |
  Set-Content (Join-Path $layout "AppxManifest.xml") -Encoding UTF8

# Resource index for the scale and target-size logo variants.
$makepri = Find-SdkTool "makepri.exe"
if ($makepri) {
  Push-Location $layout
  & $makepri createconfig /cf priconfig.xml /dq en-US /o | Out-Null
  & $makepri new /pr . /cf priconfig.xml /of resources.pri /o | Out-Null
  Remove-Item priconfig.xml
  Pop-Location
} else {
  Write-Host "makepri.exe not found: logos will use the base names only." -ForegroundColor Yellow
}

$release = Join-Path $root "Release"
New-Item -ItemType Directory -Force -Path $release | Out-Null
$store = Join-Path $release "ArduinoRepairTool_${ver}_Store.msix"
& $makeappx pack /d $layout /p $store /o
if ($LASTEXITCODE -ne 0) { Fail "makeappx could not pack the layout (see above)." }
Write-Host ""
Write-Host "Store package: $store" -ForegroundColor Green

if ($TestSign) {
  $signtool = Find-SdkTool "signtool.exe"
  if (-not $signtool) { Fail "signtool.exe was not found (Windows SDK)." }
  $pfx = Join-Path $here "test-certificate.pfx"
  $cer = Join-Path $release "ArduinoRepairTool_TestCertificate.cer"
  $pass = ConvertTo-SecureString -String "test" -Force -AsPlainText
  if (-not (Test-Path $pfx)) {
    $cert = New-SelfSignedCertificate -Type Custom -Subject $publisher -KeyUsage DigitalSignature `
      -FriendlyName "Arduino Repair Tool test package" -CertStoreLocation "Cert:\CurrentUser\My" `
      -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")
    Export-PfxCertificate -Cert $cert -FilePath $pfx -Password $pass | Out-Null
    Export-Certificate -Cert $cert -FilePath $cer | Out-Null
  }
  $test = Join-Path $release "ArduinoRepairTool_${ver}_Test.msix"
  Copy-Item $store $test -Force
  & $signtool sign /fd SHA256 /f $pfx /p test $test
  if ($LASTEXITCODE -ne 0) { Fail "signtool could not sign the test package." }
  Write-Host "Test package:  $test" -ForegroundColor Green
  Write-Host "Certificate:   $cer (trust it once, see README > Microsoft Store package)"
}
