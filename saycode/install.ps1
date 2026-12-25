# SayCode installer for Windows.
#
#   irm https://download.getsaywork.com/saycode/install.ps1 | iex
#
# Installs into %LOCALAPPDATA%\SayCode:
#   bin\saycode.exe          the SayCode agent (built from this repository)
#   bin\codex-*.exe          the two programs its strong Windows fence needs, of the same build
#   companion\               @saywork/saycode: Saywork sign-in and SayCode's own tools
# and writes %USERPROFILE%\.saycode\config.toml (kept if it already exists).
# Every file comes from the release manifest and is checked against its SHA-256.
# Needs Node.js 22 or newer for the companion.

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$Feed = if ($env:SAYCODE_FEED) { $env:SAYCODE_FEED } else { 'https://download.getsaywork.com/saycode/latest.json' }
$Root = Join-Path $env:LOCALAPPDATA 'SayCode'
$Bin = Join-Path $Root 'bin'
$Companion = Join-Path $Root 'companion'
$SayHome = if ($env:SAYCODE_AGENT_HOME) { $env:SAYCODE_AGENT_HOME } else { Join-Path $env:USERPROFILE '.saycode' }

function Say($text) { Write-Host "  $text" }

# 1. Node.js 22+ (the companion runs on it). Installed with winget when it is missing or too old.
function Get-NodeMajor { $n = Get-Command node -ErrorAction SilentlyContinue; if (-not $n) { return 0 }; return [int](((& node -p 'process.versions.node') -split '\.')[0]) }
if ((Get-NodeMajor) -lt 22) {
  $winget = Get-Command winget -ErrorAction SilentlyContinue
  if (-not $winget) { throw 'SayCode needs Node.js 22 or newer. Install it from https://nodejs.org and run this again.' }
  Say 'Installing Node.js (SayCode needs it)...'
  & winget install --id OpenJS.NodeJS.LTS -e --silent --accept-package-agreements --accept-source-agreements | Out-Null
  # This window does not see the new PATH yet: read it again from the registry.
  $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')
  if ((Get-NodeMajor) -lt 22) { throw 'Node.js could not be installed automatically. Install it from https://nodejs.org and run this again.' }
}
$NodeExe = (Get-Command node).Source

# 2. The release manifest: version, file addresses and checksums.
Say 'Checking the latest SayCode...'
$manifest = Invoke-RestMethod $Feed
New-Item -ItemType Directory -Force -Path $Bin, $SayHome | Out-Null

function Get-Verified($file, $target) {
  $temp = "$target.download"
  Invoke-WebRequest -Uri $file.url -OutFile $temp -UseBasicParsing
  $actual = (Get-FileHash -Algorithm SHA256 $temp).Hash.ToLowerInvariant()
  if ($actual -ne ([string]$file.sha256).ToLowerInvariant()) { Remove-Item $temp -Force; throw "The download of $($file.url) did not match its checksum. Nothing was changed." }
  Move-Whole $temp $target
}

# Puts a finished file in the place of another one, or leaves the other one there. It is on the disk for real before its
# name changes: without that a power cut can leave an empty file under the new name.
function Move-Whole($temp, $target) {
  $handle = [System.IO.File]::Open($temp, 'Open', 'ReadWrite'); try { $handle.Flush($true) } finally { $handle.Dispose() }
  for ($try = 1; ; $try++) {
    try { if (Test-Path $target) { [System.IO.File]::Replace($temp, $target, [NullString]::Value) } else { [System.IO.File]::Move($temp, $target) }; return }
    catch { if ($try -ge 10) { throw }; Start-Sleep -Milliseconds 200 }
  }
}
function Write-Whole($target, $text) {
  $temp = "$target.new"
  [System.IO.File]::WriteAllText($temp, $text, (New-Object System.Text.UTF8Encoding($false)))
  Move-Whole $temp $target
}
# Does this program start at all?
function Test-Starts($program) { try { $said = & $program --version 2>$null; return ($LASTEXITCODE -eq 0) -and ("$said" -match '\d+\.\d+') } catch { return $false } }

# The programs of this release's zip, with their checksums: saycode.exe and the two of the strong Windows fence. A release
# from before them names none and is installed as it always was.
$Fence = 'codex-windows-sandbox-setup.exe', 'codex-command-runner.exe'
$Programs = [ordered]@{}
if ($manifest.files.windows.programs) { foreach ($one in $manifest.files.windows.programs.PSObject.Properties) { $Programs[$one.Name] = ([string]$one.Value).ToLowerInvariant() } }
foreach ($name in $Programs.Keys) { if ($name -ne 'saycode.exe' -and $Fence -notcontains $name) { throw "This release names a program SayCode does not know: $name. Nothing was changed." } }
# Which of them is not there, or not whole?
function Get-Missing($folder) {
  foreach ($name in $Programs.Keys) {
    $file = Join-Path $folder $name
    if (-not (Test-Path $file) -or (Get-FileHash -Algorithm SHA256 $file).Hash.ToLowerInvariant() -ne $Programs[$name]) { $name }
  }
}

# 3. The agent. Everything is fetched and checked first, and only then changed over, all of it together (part 5): when one
# part cannot come, the person keeps the SayCode that worked.
Say "Installing SayCode $($manifest.version)..."
$exe = Join-Path $Bin 'saycode.exe'
# One install at a time: the VS Code extension and a terminal install's own updater can each start one. The lock is a file
# this program holds open. Only one can, however long it takes, and Windows takes it away when the program ends, also
# after a crash.
$InstallLock = Join-Path $Root 'installing.lock'
if ($LockFile) { $LockFile.Dispose() }   # run again in the same window after Ctrl+C
$LockFile = $null
$Coming = Join-Path $Root 'unpacked'
function Clear-Downloads { foreach ($left in $Coming, "$Companion.new", (Join-Path $Root 'saycode.zip'), (Join-Path $Root 'companion.tgz'), (Join-Path $Root 'models.json.new')) { Remove-Item -Recurse -Force $left, "$left.download" -ErrorAction SilentlyContinue } }
# An install that fails cleans up and gives the lock back, so trying again does not have to wait. The refusal below comes
# here too, without a lock: another install's files are never touched.
trap { if ($LockFile) { Clear-Downloads; $LockFile.Dispose(); $LockFile = $null }; break }
try { $LockFile = New-Object System.IO.FileStream($InstallLock, [System.IO.FileMode]::OpenOrCreate, [System.IO.FileAccess]::ReadWrite, [System.IO.FileShare]::None, 8, [System.IO.FileOptions]::DeleteOnClose) }
catch { if ($_.Exception.GetBaseException() -is [System.UnauthorizedAccessException]) { throw }; throw 'SayCode is already being updated. It will be ready in a few minutes.' }
# A release that changes only the companion points at the same engine zip (publish-saycode3 --same-engine): the 138 MB
# download is skipped when the engine installed last time is that same file and still starts: one that a power cut
# damaged is fetched again, and so is one that lost a program of its fence.
$EngineSha = ([string]$manifest.files.windows.sha256).ToLowerInvariant()
$prior = $null
try { $prior = Get-Content -Raw (Join-Path $Root 'version.json') | ConvertFrom-Json } catch { $prior = $null }
$sameEngine = ($null -ne $prior) -and ([string]$prior.engine).ToLowerInvariant() -eq $EngineSha -and (Test-Path $exe) -and (Test-Starts $exe) -and -not @(Get-Missing $Bin).Count
if ($sameEngine) {
  Say 'The agent itself is unchanged; updating the rest.'
} else {
  $zip = Join-Path $Root 'saycode.zip'
  Get-Verified $manifest.files.windows $zip
  if (Test-Path $Coming) { Remove-Item -Recurse -Force $Coming }
  Expand-Archive -Path $zip -DestinationPath $Coming -Force
  # Started once before it replaces anything: a computer it does not work on keeps the SayCode it has.
  if (-not (Test-Starts (Join-Path $Coming 'saycode.exe'))) { throw 'This SayCode does not start on this computer. Nothing was changed.' }
  $missing = @(Get-Missing $Coming)
  if ($missing.Count) { throw "This release came without $($missing -join ' and '), or it is damaged. Nothing was changed." }
}

# 4. The companion (sign-in + tools).
$tgz = Join-Path $Root 'companion.tgz'
Get-Verified $manifest.files.companion $tgz
# Made whole in a folder of its own and then changed over by name. A SayCode that is working never meets half a file: an
# empty guard says nothing, and saying nothing means yes.
$Fresh = "$Companion.new"
$Before = "$Companion.old"
if (-not (Test-Path $Companion) -and (Test-Path $Before)) { Move-Item $Before $Companion }   # an install that was cut off in between
foreach ($left in $Fresh, $Before) { if (Test-Path $left) { Remove-Item -Recurse -Force $left } }
New-Item -ItemType Directory -Force -Path $Fresh | Out-Null
& npm install --prefix $Fresh --omit=dev --no-audit --no-fund $tgz | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'Installing the SayCode companion with npm failed. Nothing was changed.' }
Remove-Item $tgz -Force
foreach ($part in 'bin\saycode.mjs', 'mcp\saycode-tools.mjs', 'lib\guard.mjs', 'lib\guardcore.mjs', 'lib\verify.mjs') {
  $one = Get-Item (Join-Path $Fresh "node_modules\@saywork\saycode\$part") -ErrorAction SilentlyContinue
  if (-not $one -or $one.Length -eq 0) { throw 'The SayCode companion is missing files. Nothing was changed.' }
}
Get-Verified $manifest.files.models (Join-Path $Root 'models.json.new')
# On the disk for real before the names change.
foreach ($one in @(Get-ChildItem -Recurse -File $Fresh)) { try { $handle = [System.IO.File]::Open($one.FullName, 'Open', 'ReadWrite'); $handle.Flush($true); $handle.Dispose() } catch { } }

# 5. The change-over.
# Windows refuses to rename a folder while a program has a file in it open: tried for ten seconds, then nothing changes.
for ($try = 1; ; $try++) {
  try {
    if (Test-Path $Companion) { [System.IO.Directory]::Move($Companion, $Before) }
    try { [System.IO.Directory]::Move($Fresh, $Companion) } catch { if (Test-Path $Before) { [System.IO.Directory]::Move($Before, $Companion) }; throw }
    break
  } catch { if ($try -ge 20) { throw 'SayCode is in use and could not be updated. Close it and run this again. You still have the one from before.' }; Start-Sleep -Milliseconds 500 }
}
# Windows cannot overwrite a running program but can rename it: a running SayCode (a terminal session, a VS Code chat) keeps
# going on the renamed copy and every new start opens the new version, so an update never has to wait for everything to
# close. Copies set aside earlier are deleted once nothing runs them.
if (-not $sameEngine) {
  # The programs of the fence first and saycode.exe last: all of them change, or all of them go back. One that this release
  # does not have goes away with the old saycode.exe: it belongs to that build.
  $stamp = (Get-Date).ToUniversalTime().ToString('yyyyMMddHHmmss')
  $moved = @()
  try {
    foreach ($name in $Fence + 'saycode.exe') {
      $live = Join-Path $Bin $name
      $arriving = Join-Path $Coming $name
      $aside = "$live.old-$stamp"
      if (Test-Path $live) { [System.IO.File]::Move($live, $aside) }
      $moved += , @($live, $aside)
      if (Test-Path $arriving) { Move-Whole $arriving $live }
    }
  } catch {
    foreach ($one in $moved) { if (Test-Path $one[0]) { Remove-Item -Force $one[0] }; if (Test-Path $one[1]) { [System.IO.File]::Move($one[1], $one[0]) } }
    # The companion goes back too: the two belong together.
    [System.IO.Directory]::Move($Companion, $Fresh); if (Test-Path $Before) { [System.IO.Directory]::Move($Before, $Companion) }
    throw 'The SayCode program could not be replaced. Close SayCode and run this again. You still have the one from before.'
  }
}
Move-Whole (Join-Path $Root 'models.json.new') (Join-Path $SayHome 'models.json')
Get-ChildItem -Path $Bin -Filter '*.exe.old-*' -ErrorAction SilentlyContinue | ForEach-Object { Remove-Item -Force $_.FullName -ErrorAction SilentlyContinue }
Remove-Item -Recurse -Force $Before -ErrorAction SilentlyContinue
Clear-Downloads
$CompanionRoot = Join-Path $Companion 'node_modules\@saywork\saycode'
$Cli = Join-Path $CompanionRoot 'bin\saycode.mjs'
$Tools = Join-Path $CompanionRoot 'mcp\saycode-tools.mjs'

# 5a. Configuration. A person's own config is never overwritten; the model catalog is SayCode's and always the release's.
function Write-Config($file, $name) {
  $target = Join-Path $SayHome $name
  if (Test-Path $target) { Say "Kept your $name."; return }
  $temp = Join-Path $Root "$name.template"
  Get-Verified $file $temp
  $text = [System.IO.File]::ReadAllText($temp)
  Remove-Item $temp -Force
  $esc = { param($p) $p.Replace('\', '\\') }
  $text = $text.Replace('{{SAYCODE_NODE}}', (& $esc $NodeExe)).Replace('{{SAYCODE_CLI}}', (& $esc $Cli)).Replace('{{SAYCODE_TOOLS}}', (& $esc $Tools)).Replace('{{SAYCODE_HOME}}', $SayHome.Replace('\', '/'))
  Write-Whole $target $text
}
Write-Config $manifest.files.config 'config.toml'
Write-Config $manifest.files.pro 'pro.config.toml'

# 5b. SayCode's own engine files: the done-gate (type check, tests, page check before a turn may end), the guard
# against commands that cannot be undone, and the explorer/reviewer helpers. Refreshed on every install; a person's
# own hooks are kept (engine-config.mjs). The companion also refreshes them at every session start.
& $NodeExe $Cli engine-setup | Out-Null

# 6. PATH (current user only).
$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
if (-not (($userPath -split ';') -contains $Bin)) {
  [Environment]::SetEnvironmentVariable('Path', (($userPath.TrimEnd(';'), $Bin) -join ';').TrimStart(';'), 'User')
  $env:Path = "$env:Path;$Bin"
}

# 7. What is installed, for updates (the VS Code extension and a later run of this script read it).
$installed = [ordered]@{ version = $manifest.version; installed = (Get-Date).ToUniversalTime().ToString('o'); engine = $EngineSha; programs = $Programs; node = $NodeExe; companion = $Cli; tools = $Tools }
if (-not $Programs.Count) { $installed.Remove('programs') }
Write-Whole (Join-Path $Root 'version.json') ($installed | ConvertTo-Json)
$LockFile.Dispose(); $LockFile = $null

# 8. Sign in once (the companion keeps it in Windows Credential Manager). Editors sign in their own way.
if (-not $env:SAYCODE_NO_LOGIN) {
  & $NodeExe $Cli token *> $null
  if ($LASTEXITCODE -ne 0) {
    Say 'Sign in to Saywork to finish:'
    & $NodeExe $Cli login
  }
}

Say ''
Say "SayCode $($manifest.version) is installed. Open a new terminal in your project and run: saycode"
