param([string]$Kit, [string]$Work, [int]$Port)
$ErrorActionPreference = 'Stop'
$t = $null; $e = $null
$ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $Kit 'duckyprobe.ps1'), [ref]$t, [ref]$e)
"parse errors: $($e.Count)"
$src = ($ast.FindAll({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] }, $false) | ForEach-Object { $_.Extent.Text }) -join "`n"
Invoke-Expression $src.Replace('[Console]::IsInputRedirected', '$false').Replace('$PSScriptRoot', '$root')
$q = New-Object Collections.Queue
function Read-Line($p) { if (-not $q.Count) { throw 'TEST: asked again' }; $q.Dequeue() }
$script:running = $false
function Test-BoxRunning { return $script:running }
$web = Join-Path $Work 'web'; $root = Join-Path $Work 'kit'
$at = "http://127.0.0.1:$Port"
$releasesUrl = "$at/releases.json"; $downloadRoot = "$at/dl/"
$versionFile = Join-Path $root 'version.txt'; $updateFile = Join-Path $root 'update.txt'
Add-Type -AssemblyName System.IO.Compression.FileSystem
New-Item -ItemType Directory -Force "$web\dl" | Out-Null
function New-Zip($name, $label) {
  $d = Join-Path $Work "make-$name"
  New-Item -ItemType Directory -Force "$d\duckyprobe\box" | Out-Null
  Copy-Item "$Kit\duckyprobe.ps1", "$Kit\1-start.cmd" "$d\duckyprobe"
  [IO.File]::WriteAllText("$d\duckyprobe\box\a.txt", "new $name"); [IO.File]::WriteAllText("$d\duckyprobe\added.txt", 'added')
  if ($label) { [IO.File]::WriteAllText("$d\duckyprobe\version.txt", "$label`n") }
  [IO.Compression.ZipFile]::CreateFromDirectory($d, "$web\dl\$name.zip")
  return "sha256:$(Get-Sha "$web\dl\$name.zip")"
}
$good = New-Zip 'good' 'v2.1.10 beta'; $nolabel = New-Zip 'nolabel' ''; $other = New-Zip 'other' 'v2.1.03 beta'
function Rel($tag, $pre, $zip, $digest, $url) { if (-not $url) { $url = "$at/dl/$zip.zip" }; @{ tag_name = $tag; draft = $false; prerelease = $pre; assets = @(@{ name = 'duckyprobe.zip'; digest = $digest; browser_download_url = $url }) } }
function Reset-Kit($version, $mode, $list) {
  if (Test-Path $root) { Get-ChildItem $root -Recurse -File -Force | ForEach-Object { [IO.File]::Delete($_.FullName) } }
  New-Item -ItemType Directory -Force "$root\box" | Out-Null
  [IO.File]::WriteAllText("$root\duckyprobe.ps1", 'old'); [IO.File]::WriteAllText("$root\box\a.txt", 'old'); [IO.File]::WriteAllText("$root\port.txt", '8795')
  Copy-Item "$Kit\1-start.cmd" $root
  [IO.File]::WriteAllText($versionFile, "$version`n")
  if ($mode) { Set-UpdateMode $mode }
  [IO.File]::WriteAllText("$web\releases.json", (ConvertTo-Json @($list) -Depth 6))
  $q.Clear(); $script:running = $false
  (New-Object Net.WebClient).DownloadString("$at/reset") | Out-Null
}
$fails = 0
function Check($name, $ok) { if ($ok) { "PASS  $name" } else { $script:fails++; "FAIL  $name" } }
function State { "$(Get-MyVersion)|$([IO.File]::ReadAllText("$root\box\a.txt"))|$(Test-Path "$root\added.txt")|$([IO.File]::ReadAllText("$root\port.txt"))|$([IO.File]::ReadAllText("$root\duckyprobe.ps1").Length -gt 9)" }
$isOld = 'v2.1.02 beta|old|False|8795|False'; $isNew = 'v2.1.10 beta|new good|True|8795|True'
$beta = Rel 'v2.1.10' $true 'good' $good
Reset-Kit 'v2.1.02 beta' '' @((Rel 'v2.1.9' $true 'x' $good), $beta, (Rel 'v2.1.02' $true 'x' $good))
Check 'beta kit takes the highest number, 2.1.10 over 2.1.9' ((Find-Update).Tag -eq 'v2.1.10')
Reset-Kit 'v2.1.02' '' @($beta); Check 'normal kit does not take a beta' ($null -eq (Find-Update))
Reset-Kit 'v2.1.02' '' @((Rel 'v2.2.00' $false 'x' $good)); Check 'normal kit takes a normal release' ((Find-Update).Tag -eq 'v2.2.00')
Reset-Kit 'v2.1.10 beta' '' @($beta, (Rel 'v2.0.00' $false 'x' $good)); Check 'same or older is not offered' ($null -eq (Find-Update))
Reset-Kit 'v2.1.02 beta' '' @((Rel 'v2.1.10' $true 'x' $null), (Rel 'v2.1.11' $true 'x' $good 'https://evil.example/duckyprobe.zip'), (Rel 'test' $true 'x' $good)); Check 'no checksum, other address or odd name is skipped' ($null -eq (Find-Update))
Reset-Kit 'v2.1.02 beta' 'off' @($beta); $r = Update-OnStart; Check 'off: no request leaves the PC' (-not $r -and (New-Object Net.WebClient).DownloadString("$at/hits") -eq '0' -and (State) -eq $isOld)
Reset-Kit 'v2.1.02 beta' 'on' @($beta); $r = Update-OnStart 6>$null; Check 'on: installs, own settings stay' ($r -and (State) -eq $isNew -and (Get-UpdateMode) -eq 'on' -and -not (Test-Path "$root\.update"))
Reset-Kit 'v2.1.02 beta' 'on' @($beta); $script:running = $true; $r = Update-OnStart 6>$null; Check 'on, but running: waits' (-not $r -and (State) -eq $isOld)
Reset-Kit 'v2.1.02 beta' '' @($beta); $q.Enqueue('3'); $r = Update-OnStart 6>$null; Check 'ask, not now' (-not $r -and (State) -eq $isOld -and (Get-UpdateMode) -eq 'ask')
Reset-Kit 'v2.1.02 beta' '' @($beta); $q.Enqueue('1'); $r = Update-OnStart 6>$null; Check 'ask, once' ($r -and (State) -eq $isNew -and (Get-UpdateMode) -eq 'ask')
Reset-Kit 'v2.1.02 beta' '' @($beta); $q.Enqueue('2'); $r = Update-OnStart 6>$null; Check 'ask, always' ($r -and (State) -eq $isNew -and (Get-UpdateMode) -eq 'on')
Reset-Kit 'v2.1.02 beta' 'on' @((Rel 'v2.1.10' $true 'good' ('sha256:' + 'a' * 64))); $r = Update-OnStart 6>$null; Check 'changed download: refused, nothing written' (-not $r -and (State) -eq $isOld)
Reset-Kit 'v2.1.02 beta' 'on' @((Rel 'v2.1.10' $true 'nolabel' $nolabel)); $r = Update-OnStart 6>$null; Check 'kit without version.txt: refused' (-not $r -and (State) -eq $isOld)
Reset-Kit 'v2.1.02 beta' 'on' @((Rel 'v2.1.10' $true 'other' $other)); $r = Update-OnStart 6>$null; Check 'kit of another version: refused' (-not $r -and (State) -eq $isOld)
Reset-Kit 'v2.1.02 beta' 'on' @($beta); $lock = [IO.File]::Open("$root\duckyprobe.ps1", 'Open', 'Read', 'Read'); $r = Update-OnStart 6>$null; $lock.Dispose(); Check 'a locked file: old version put back' (-not $r -and (State) -eq $isOld)
Reset-Kit 'v2.1.02 beta' 'on' @($beta); $releasesUrl = 'http://127.0.0.1:1/x'; $r = Update-OnStart 6>$null; Check 'no internet: goes on' (-not $r -and (State) -eq $isOld)
$releasesUrl = "$at/releases.json"
foreach ($c in @(@('1', 'on'), @('2', 'off'), @('3', 'ask'))) { Reset-Kit 'v2.1.02 beta' '' @($beta); $q.Enqueue($c[0]); Show-Update 6>$null; Check "menu $($c[0]) = $($c[1])" ((Get-UpdateMode) -eq $c[1]) }
Reset-Kit 'v2.1.02 beta' 'off' @($beta); $q.Enqueue('4'); $q.Enqueue('1'); Show-Update 6>$null; Check 'menu 4 installs by hand while off' ((State) -eq $isNew -and (Get-UpdateMode) -eq 'off')
"failed: $fails"
