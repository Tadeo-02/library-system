# For CI: installs the app for real, starts it, and checks that uninstalling keeps the data.
# Don't run it on a computer that uses the app: it removes the app at the end.
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Only for CI: this uninstalls the app.' }

$setup = Get-Item "$PSScriptRoot/../src-tauri/target/release/bundle/nsis/*-setup.exe"
'{0}: {1:N1} MB' -f $setup.Name, ($setup.Length / 1MB)

$program = Join-Path $env:LOCALAPPDATA 'Library System'
$exe = Join-Path $program 'library-system.exe'
$data = Join-Path $env:APPDATA 'com.tadeo.librarysystem'
$database = Join-Path $data 'library.db'

function Install { Start-Process $setup.FullName -ArgumentList '/S' -Wait }

function Start-App {
	$app = Start-Process $exe -PassThru
	Start-Sleep -Seconds 20
	if ($app.HasExited) { throw "The app closed by itself, code $($app.ExitCode)" }
	if (-not (Test-Path $database)) { throw "No database at $database" }
	Stop-Process $app
	$app.WaitForExit()
}

Install
if (-not (Test-Path $exe)) { throw "Not installed at $exe" }
$links = Get-ChildItem "$env:APPDATA/Microsoft/Windows/Start Menu/Programs" -Recurse -Filter 'Library System.lnk'
if (-not $links) { throw 'No Start Menu shortcut' }
Start-App
if (-not (Get-ChildItem "$data/backups/library-*.db")) { throw 'No automatic backup' }
'Installed, started and backed up.'

# Installing again is how the shop updates.
Install
if (-not (Test-Path $database)) { throw 'Updating removed the data' }
Start-App
'Updated and started.'

Start-Process (Join-Path $program 'uninstall.exe') -ArgumentList '/S' -Wait
for ($i = 0; (Test-Path $exe) -and $i -lt 30; $i++) { Start-Sleep -Seconds 1 }
if (Test-Path $exe) { throw 'Still installed' }
if (-not (Test-Path $database)) { throw 'Uninstalling removed the data' }
'Uninstalled. The data is still there.'
