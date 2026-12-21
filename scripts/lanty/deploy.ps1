# Copies the built app into a portable folder. Never touches an existing Data folder.
#   -SeedFrom: a portable Handy folder. On the first deploy only, takes its
#              settings (not its API keys) and downloaded speech models.
param(
  [Parameter(Mandatory)][string]$Destination,
  [string]$Build = "$PSScriptRoot\..\..\src-tauri\target\release",
  [string]$SeedFrom
)
$ErrorActionPreference = 'Stop'
$tauri = Resolve-Path "$PSScriptRoot\..\..\src-tauri"
New-Item -ItemType Directory -Force $Destination | Out-Null
Copy-Item "$Build\lanty.exe" $Destination -Force
Copy-Item "$tauri\transcribe-libs\*.dll" $Destination -Force
Copy-Item "$tauri\resources" $Destination -Recurse -Force
Copy-Item "$tauri\..\LICENSE" $Destination -Force

$data = Join-Path $Destination 'Data'
if ((Test-Path $data) -or -not $SeedFrom) { "Deployed to $Destination"; return }

New-Item -ItemType Directory $data | Out-Null
$from = Join-Path $SeedFrom 'Data'
$store = Get-Content "$from\settings_store.json" -Raw -Encoding UTF8 | ConvertFrom-Json
$s = $store.settings
$s.PSObject.Properties.Remove('post_process_api_keys')
$s.autostart_enabled = $false       # both apps starting would fight over the shortcut
$s.update_checks_enabled = $false
$json = $store | ConvertTo-Json -Depth 20
[IO.File]::WriteAllText("$data\settings_store.json", $json, (New-Object Text.UTF8Encoding $false))

# Handy stores a model as a link to a blob. Copy the real file instead, so the
# folder also works on drives without link support.
foreach ($repo in Get-ChildItem "$from\huggingface\hub" -Directory -Filter 'models--*') {
  $to = "$data\huggingface\hub\$($repo.Name)"
  New-Item -ItemType Directory -Force "$to\refs" | Out-Null
  Copy-Item "$($repo.FullName)\refs\*" "$to\refs" -Recurse
  foreach ($rev in Get-ChildItem "$($repo.FullName)\snapshots" -Directory) {
    New-Item -ItemType Directory -Force "$to\snapshots\$($rev.Name)" | Out-Null
    foreach ($file in Get-ChildItem $rev.FullName -File) {
      [IO.File]::Copy($file.FullName, "$to\snapshots\$($rev.Name)\$($file.Name)")
    }
  }
}
if (Test-Path "$from\models") { Copy-Item "$from\models" $data -Recurse -Force }
"Deployed to $Destination with settings and models from $SeedFrom"
