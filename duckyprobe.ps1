# SPDX-FileCopyrightText: 2026 BananaSpaGetti
# SPDX-License-Identifier: AGPL-3.0-only
# Additional terms under section 7: see NOTICE

param([ValidateSet('start','test','key','stop','update')][string]$Action = 'start')

$ErrorActionPreference = 'Stop'
trap { Write-Host "$_" -ForegroundColor Red; if (-not [Console]::IsInputRedirected) { Read-Host 'Press Enter to close' | Out-Null }; exit 1 }
[Console]::OutputEncoding = [Text.Encoding]::UTF8
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
$env:Path = 'C:\Program Files\Docker\Docker\resources\bin;' + $env:Path
$compose = Join-Path $PSScriptRoot 'compose.yml'
$envFile = Join-Path $PSScriptRoot '.env'
$labNets = '172.31.79', '172.29.79', '172.27.79', '10.79.31', '10.179.31', '192.168.179', '192.168.231'
$portFile = Join-Path $PSScriptRoot 'port.txt'
$versionFile = Join-Path $PSScriptRoot 'version.txt'
$updateFile = Join-Path $PSScriptRoot 'update.txt'
$releasesUrl = 'https://api.github.com/repos/BananaSpaGetti/duckyprobe/releases?per_page=20'
$downloadRoot = 'https://github.com/BananaSpaGetti/duckyprobe/releases/download/'
$port = if ($env:PANEL_PORT) { $env:PANEL_PORT } elseif (Test-Path -LiteralPath $portFile) { "$(Get-Content -LiteralPath $portFile -TotalCount 1)".Trim() } else { '8790' }
if ($port -notmatch '^\d{2,5}$' -or [int]$port -lt 1 -or [int]$port -gt 65535) { throw 'port.txt must hold only a port number, for example 8795' }
$env:PANEL_PORT = $port
$base = "http://127.0.0.1:$port"
$modelUrl = if ($env:MODEL_URL) { $env:MODEL_URL } else { 'https://api.bananaspagetti.dev/v1' }
$modelUrlHere = $modelUrl.Replace('host.docker.internal', '127.0.0.1')
$mayRefuse = ' (may refuse security testing, see README)'
$services = @(
  @{ Name = 'OpenRouter'; Provider = 'openai'; Url = 'https://openrouter.ai/api/v1'; Note = '' }
  @{ Name = 'OpenAI'; Provider = 'openai-responses'; Url = 'https://api.openai.com/v1'; Note = $mayRefuse }
  @{ Name = 'Anthropic'; Provider = 'anthropic'; Url = 'https://api.anthropic.com'; Note = $mayRefuse }
  @{ Name = 'Google Gemini'; Provider = 'openai'; Url = 'https://generativelanguage.googleapis.com/v1beta/openai'; Note = $mayRefuse }
)

function Invoke-Docker { $ErrorActionPreference = 'Continue'; $out = $null | & docker @args 2>&1 | ForEach-Object { "$_" }; return @{ Ok = ($LASTEXITCODE -eq 0); Out = $out } }
function Invoke-Box { return Invoke-Docker compose -f $compose exec -T engine @args }
function Get-LabNet {
  if (Test-Path -LiteralPath $envFile) { foreach ($l in Get-Content -LiteralPath $envFile) { if ($l -match '^LAB_NET=([0-9.]+)$') { return $Matches[1] } } }
  return $labNets[0]
}
function Set-LabNet([string]$Net) {
  $keep = @(if (Test-Path -LiteralPath $envFile) { Get-Content -LiteralPath $envFile | Where-Object { $_ -notlike 'LAB_NET=*' } })
  [IO.File]::WriteAllText($envFile, ((@($keep) + "LAB_NET=$Net") -join "`n") + "`n")
}
function Start-Compose {
  $r = Invoke-Docker compose -f $compose up -d
  foreach ($n in $labNets) {
    if ($r.Ok -or "$($r.Out)" -notlike '*Pool overlaps*') { break }
    Set-LabNet $n
    $r = Invoke-Docker compose -f $compose up -d
  }
  return $r
}
function Assert-Ok($r) { if (-not $r.Ok) { throw (($r.Out | Select-Object -Last 15) -join [Environment]::NewLine) } }

function Read-Secret([string]$Prompt) {
  if ([Console]::IsInputRedirected) { return [Console]::In.ReadLine() }
  $p = [Runtime.InteropServices.Marshal]::SecureStringToBSTR((Read-Host $Prompt -AsSecureString))
  try { [Runtime.InteropServices.Marshal]::PtrToStringBSTR($p) } finally { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($p) }
}

function Read-Line([string]$Prompt) {
  if ([Console]::IsInputRedirected) { Write-Host $Prompt; return [Console]::In.ReadLine() }
  return Read-Host $Prompt
}

function Invoke-Api([string]$Method, [string]$Path, $Body, [string]$Token) {
  $a = @{ Method = $Method; Uri = $base + $Path; Headers = @{}; TimeoutSec = 30; UseBasicParsing = $true }
  if ($Token) { $a.Headers.Authorization = "Bearer $Token" }
  if ($null -ne $Body) { $a.Body = [Text.Encoding]::UTF8.GetBytes(($Body | ConvertTo-Json -Depth 8 -Compress)); $a.ContentType = 'application/json' }
  Invoke-RestMethod @a
}

function Wait-Panel {
  for ($i = 0; $i -lt 180; $i++) {
    try { return Invoke-Api GET '/api/auth/status' $null $null } catch { Start-Sleep 1 }
  }
  throw 'DuckyProbe did not answer within 3 minutes'
}

function Get-Login {
  $p = Read-Secret 'DuckyProbe password'
  try { return (Invoke-Api POST '/api/auth/login' @{ username = 'ARTEX'; password = $p } $null).token } catch {
    $code = 0
    if ($_.Exception.Response) { $code = [int]$_.Exception.Response.StatusCode }
    if ($code -eq 401) { throw 'Wrong password' }
    if ($code -eq 429) { throw 'Too many wrong passwords. Wait a while, then try again.' }
    throw "Could not sign in (code $code)"
  }
}

function Get-Refusal($Err) {
  $r = $Err.Exception.Response
  $code = 0
  if ($r) { $code = [int]$r.StatusCode }
  $text = "$($Err.ErrorDetails.Message)"
  if (-not $text -and $r -is [Net.HttpWebResponse]) {
    try {
      $s = $r.GetResponseStream()
      if ($s.CanSeek) { $s.Position = 0 }
      $text = (New-Object IO.StreamReader $s).ReadToEnd()
    } catch { }
  }
  $why = ''
  try { $why = "$(@($text | ConvertFrom-Json)[0].error.message)" } catch { }
  return @{ Code = $code; Why = $why }
}

function Test-KitKey([string]$Key) {
  try {
    $body = @{ model = 'local-main'; max_tokens = 16; messages = @(@{ role = 'user'; content = 'hi' }) } | ConvertTo-Json -Depth 5 -Compress
    Invoke-RestMethod -Method POST -Uri "$modelUrlHere/chat/completions" -Headers @{ Authorization = "Bearer $Key" } -ContentType 'application/json' -Body $body -TimeoutSec 180 -UseBasicParsing | Out-Null
    return $true
  } catch {
    $code = (Get-Refusal $_).Code
    if ($code -eq 401) { return $false }
    if ($code -eq 429) { Write-Host 'The key works, but it is busy with another job right now.'; return $true }
    throw "Could not reach the AI (code $code). The PC of the person who gave you the key may be off. Try again later."
  }
}

function Find-KeyOwner([string]$Key) {
  if ($Key -cmatch '^sk-or-') { return 'OpenRouter' }
  if ($Key -cmatch '^sk-ant-') { return 'Anthropic' }
  if ($Key -cmatch '^sk-(proj|svcacct|admin)-|^sk-.*T3BlbkFJ') { return 'OpenAI' }
  if ($Key -cmatch '^(AIza|AQ\.)') { return 'Google Gemini' }
  if ($Key -cmatch '^sk-[A-Za-z0-9_-]{43}$') { return 'kit' }
  return ''
}

function Read-Choice([string]$Prompt, [int]$Max) {
  while ($true) {
    $n = "$(Read-Line $Prompt)".Trim()
    if ($n -match '^[1-9]$' -and [int]$n -le $Max) { return [int]$n }
    Write-Host "Type a number from 1 to $Max."
    if ([Console]::IsInputRedirected) { throw 'No choice made' }
  }
}

function Test-OwnAi($Ai) {
  $say = @{ role = 'user'; content = 'hi' }
  $about = 'Checks that this model can use tools'
  $schema = @{ type = 'object'; properties = @{ text = @{ type = 'string' } } }
  $headers = @{}
  if ($Ai.Key) { $headers.Authorization = "Bearer $($Ai.Key)" } elseif ($Ai.Local) { $headers.Authorization = 'Bearer ollama' }
  $wait = 180
  if ($Ai.Local) { $wait = 900 }
  switch ($Ai.Provider) {
    { $_ -eq 'openai' -or $_ -eq 'ollama' } { $path = '/chat/completions'; $body = @{ model = $Ai.Model; messages = @($say); tools = @(@{ type = 'function'; function = @{ name = 'note'; description = $about; parameters = $schema } }) } }
    'openai-responses' { $path = '/responses'; $body = @{ model = $Ai.Model; input = @($say); store = $false; tools = @(@{ type = 'function'; name = 'note'; description = $about; parameters = $schema }) } }
    'anthropic' {
      $path = '/v1/messages'
      $headers = @{ 'x-api-key' = $Ai.Key; 'anthropic-version' = '2023-06-01' }
      $body = @{ model = $Ai.Model; max_tokens = 1024; messages = @($say); tools = @(@{ name = 'note'; description = $about; input_schema = $schema }) }
    }
  }
  Invoke-RestMethod -Method POST -Uri ($Ai.UrlHere + $path) -Headers $headers -ContentType 'application/json' -Body ($body | ConvertTo-Json -Depth 8 -Compress) -TimeoutSec $wait -MaximumRedirection 0 -UseBasicParsing | Out-Null
}

function Read-KeyOwner {
  Write-Host ''
  Write-Host 'This key does not show whose it is. Where did you get it?'
  for ($i = 0; $i -lt $services.Count; $i++) { Write-Host "  $($i + 1) = $($services[$i].Name)" }
  Write-Host "  $($services.Count + 1) = another service that works like OpenAI (you type its address)"
  Write-Host "  $($services.Count + 2) = the person who gave me this kit"
  $n = Read-Choice 'Type a number' ($services.Count + 2)
  if ($n -le $services.Count) { return $services[$n - 1].Name }
  if ($n -eq $services.Count + 1) { return 'other' }
  return 'kit'
}

function Read-OwnAi([string]$Owner, [string]$Key) {
  if ($Owner -ne 'other') { $ai = @($services | Where-Object { $_.Name -eq $Owner })[0].Clone() } else {
    $url = "$(Read-Line 'Address of the service, for example https://api.example.com/v1')".Trim() -replace '/+$' -replace '/chat/completions$'
    $u = $null
    if (-not [Uri]::TryCreate($url, [UriKind]::Absolute, [ref]$u) -or $u.Scheme -ne 'https' -or $u.UserInfo -or $u.Query -or $u.Fragment) { throw 'The address must start with https:// and must not hold a password or a key' }
    $ai = @{ Name = $u.Host; Provider = 'openai'; Url = $url }
  }
  $ai.UrlHere = $ai.Url
  $ai.Key = $Key
  $ai.ContextK = 120
  Write-Host ''
  Write-Host "This key is for $($ai.Name)$($ai.Note)."
  Write-Host "What the AI reads will be sent to $($ai.Name), and $($ai.Name) may charge you for it. It is not sent to the maker of this kit."
  return Confirm-Ai $ai
}

function Read-LocalAi {
  Write-Host ''
  Write-Host 'Start the AI on this PC first: Ollama, LM Studio, llama-server or another server that works like OpenAI.'
  $p = "$(Read-Line 'Its port (just press Enter = 11434 for Ollama; LM Studio uses 1234, llama-server 8080)')".Trim()
  if (-not $p) { $p = '11434' }
  if ($p -notmatch '^\d{2,5}$' -or [int]$p -gt 65535) { throw 'The port must be a number, for example 11434' }
  $ai = @{ Name = 'the AI on this PC'; Local = $true; Provider = 'ollama'; Port = $p; Url = "http://host.docker.internal:$p/v1"; UrlHere = "http://127.0.0.1:$p/v1"; Models = @() }
  try { $ai.Models = @((Invoke-RestMethod -Uri "$($ai.UrlHere)/models" -TimeoutSec 15 -MaximumRedirection 0 -UseBasicParsing).data | ForEach-Object { "$($_.id)" } | Where-Object { $_ }) } catch {
    if (-not $_.Exception.Response) { throw "Nothing answers on port $p of this PC. Start the AI, then try again." }
  }
  $k = "$(Read-Line 'Context size you gave the model, in thousands of tokens (at least 64, just press Enter = 128)')".Trim()
  if (-not $k) { $k = '128' }
  if ($k -notmatch '^\d{2,4}$' -or [int]$k -lt 64) { throw 'The context size must be a number of 64 or more. With less, a test cannot finish.' }
  $ai.ContextK = [int][Math]::Floor([int]$k * 15 / 16)
  Write-Host ''
  Write-Host 'What the AI reads stays on this PC.'
  for ($i = 0; $i -lt $ai.Models.Count; $i++) { Write-Host "  $($i + 1) = $($ai.Models[$i])" }
  return Confirm-Ai $ai
}

function Test-Context($ai) {
  $size = 0
  try { $size = [int]((Invoke-RestMethod -Uri "http://127.0.0.1:$($ai.Port)/api/ps" -TimeoutSec 15 -UseBasicParsing).models | Where-Object { $_.model -eq $ai.Model -or $_.name -eq "$($ai.Model):latest" } | Select-Object -First 1).context_length } catch { }
  if ($size -le 0) { return }
  if ($size -lt 64000) { throw "Ollama gave this model a context of only $size tokens, and a test needs at least 64000. Raise the context length in Ollama's settings, restart Ollama, then try again." }
  $ai.ContextK = [Math]::Min($ai.ContextK, [int][Math]::Floor($size / 1000 * 15 / 16))
}

function Confirm-Ai($ai) {
  while ($true) {
    if (-not $ai.Model) {
      if ($ai.Models) { $m = "$(Read-Line 'Which model? Type its number or its name')".Trim() } else { $m = "$(Read-Line 'Name of the model, exactly as the service writes it')".Trim() }
      if (-not $m) { throw 'No model name entered' }
      if ($ai.Models -and $m -match '^\d{1,4}$' -and [int]$m -ge 1 -and [int]$m -le $ai.Models.Count) { $m = $ai.Models[[int]$m - 1] }
      $ai.Model = $m
    }
    if ($ai.NeedKey -and -not $ai.Key) {
      $ai.Key = "$(Read-Secret 'Paste your API key (it shows as stars)')".Trim()
      if (-not $ai.Key) { throw 'No key entered' }
      if ($ai.Key -notmatch '^[\x21-\x7E]+$') { throw 'This does not look like a key: it holds a space or a special character' }
      if ($ai.Local) { $ai.Provider = 'openai' }
    }
    if ($ai.Local) { Write-Host 'Asking the AI for a first answer. Loading a large model can take a few minutes.' }
    try { Test-OwnAi $ai } catch {
      $no = Get-Refusal $_
      $code = $no.Code
      $why = $no.Why
      if ($ai.Key) { $why = $why.Replace($ai.Key, '(your key)') }
      $why = $why -replace '[\x00-\x1F\x7F-\x9F]', ' '
      if ($why.Length -gt 300) { $why = $why.Substring(0, 300) + ' ...' }
      if ($code -eq 429) { Write-Host "The key works at $($ai.Name), but it is busy or the account has no credit left. Check your balance there if tests do not start."; return $ai }
      if (-not $ai.Local -and ($code -eq 401 -or ($code -eq 400 -and $why -match '(valid API|Auth) key'))) {
        Write-Host "$($ai.Name) did not accept this key (code $code). $why"
        if ([Console]::IsInputRedirected) { throw 'The key was not saved' }
        return $null
      }
      if ($code -eq 401) { if ($ai.Key) { Write-Host 'This key is wrong or switched off. Try again.' } else { Write-Host 'This AI asks for a key.' }; $ai.Key = ''; $ai.NeedKey = $true }
      elseif ($code -eq 402) { throw "The account at $($ai.Name) has no credit left. Add credit there, then try again." }
      elseif ($code -ge 400 -and $code -lt 500) { Write-Host "Refused by $($ai.Name) (code $code). $why"; Write-Host 'Check the model name, then try again. The model must be able to use tools.'; $ai.Model = ''; if ($ai.Local) { $ai.Key = '' } }
      elseif ($ai.Local) { throw "The AI on this PC gave no answer (code $code). $why Look at its own window for the reason." }
      elseif ($code -ge 500) { throw "$($ai.Name) has a problem or is too busy right now (code $code). $why This is not your key or your internet. Wait a few minutes and try again, or use another model." }
      else { throw "No answer from $($ai.Name). $($_.Exception.Message) Check your internet connection and the address, then try again." }
      if ([Console]::IsInputRedirected -and -not ($ai.Local -and $code -eq 401)) { throw 'The key was not saved' }
      continue
    }
    if ($ai.Local) { Test-Context $ai }
    return $ai
  }
}

function Read-Ai {
  while ($true) {
    Write-Host ''
    Write-Host 'Paste your API key. It can be from Google Gemini, OpenRouter, OpenAI, Anthropic, another service, or the person who gave you this kit.'
    Write-Host 'No key? Just press Enter to use an AI that runs on this PC (Ollama, LM Studio and others).'
    $key = "$(Read-Secret 'API key (it shows as stars)')".Trim()
    if (-not $key) { return Read-LocalAi }
    if ($key -notmatch '^[\x21-\x7E]+$') {
      Write-Host 'This does not look like a key: it holds a space or a special character. Copy it again.'
      if ([Console]::IsInputRedirected) { throw 'The key was not saved' }
      continue
    }
    $owner = Find-KeyOwner $key
    if (-not $owner) { $owner = Read-KeyOwner }
    if ($owner -ne 'kit') {
      $ai = Read-OwnAi $owner $key
      if ($ai) { return $ai }
    } elseif (Test-KitKey $key) {
      return @{ Provider = 'openai'; Model = 'local-main'; Url = $modelUrl; Port = $env:MODEL_PORT; ContextK = 120; Key = $key }
    } else {
      Write-Host 'The PC of the person who gave you this kit did not accept this key. It is wrong or switched off.'
      if ([Console]::IsInputRedirected) { throw 'Wrong key' }
    }
    Write-Host 'Try another key, or close this window to stop.'
  }
}

function Save-Key([string]$Token, $Ai) {
  $open = 'off'
  if ($Ai.Port) { $open = $Ai.Port }
  Assert-Ok (Invoke-Box sh /box/local-ai.sh $open)
  Wait-Panel | Out-Null
  if ($Ai.Local) {
    $seen = Invoke-Api POST '/api/llm/models' @{ provider = $Ai.Provider; base_url = $Ai.Url; api_key = $Ai.Key } $Token
    if (-not $seen.ok) { throw "The AI answers on this PC, but the box cannot reach it: $($seen.error)" }
  }
  Invoke-Api POST '/api/llm' @{ provider = $Ai.Provider; model = $Ai.Model; base_url = $Ai.Url; api_key = $Ai.Key; context_window_k = $Ai.ContextK } $Token | Out-Null
  Invoke-Api POST '/api/llm/retry-policy' @{ connect = @{ attempts = 20; interval_ms = 6000 }; stream = @{ attempts = 5; interval_ms = 6000 }; intent = @{ attempts = 5; interval_ms = 20000 } } $Token | Out-Null
  Invoke-Api PUT '/api/settings' @{ traffic_capture = $true; agent_traffic_binding = $true; traffic_retention_days = 30; web_search_enabled = $false; workers = 1; task_concurrency_enabled = $true; task_concurrency_limit = 1 } $Token | Out-Null
  Assert-Ok (Invoke-Box touch /opt/artex/.keyset)
  Write-Host 'Saved'
}

function Start-Box {
  if (-not (Get-Command docker -ErrorAction SilentlyContinue)) { throw 'Docker Desktop is not installed. Get it from https://www.docker.com/products/docker-desktop/ and run this again.' }
  if (-not (Invoke-Docker info).Ok) {
    Write-Host 'Starting Docker Desktop ...'
    $desktop = Join-Path $env:ProgramFiles 'Docker\Docker\Docker Desktop.exe'
    if (-not (Test-Path $desktop)) { throw 'Open Docker Desktop yourself, then try again.' }
    Start-Process $desktop
    for ($i = 0; $i -lt 120 -and -not (Invoke-Docker info).Ok; $i++) { Start-Sleep 2 }
    if (-not (Invoke-Docker info).Ok) { throw 'Docker Desktop did not start within 4 minutes' }
  }
  Write-Host 'Starting the DuckyProbe box ...'
  $mine = (Invoke-Docker compose -f $compose ps -q --status running engine).Out
  if (-not $mine -and (Get-NetTCPConnection -LocalPort $port -State Listen -ErrorAction SilentlyContinue)) { throw "Port $port is used by another program. Create port.txt in this folder with another number, for example 8795, then try again." }
  Assert-Ok (Start-Compose)
  for ($i = 0; $i -lt 90 -and -not (Invoke-Box docker info).Ok; $i++) { Start-Sleep 1 }
  if ((Invoke-Box sh /box/ready.sh).Ok) {
    Assert-Ok (Invoke-Box docker compose up -d --no-build)
  } else {
    if ((Invoke-Box test -f /opt/artex/.installed).Ok) { Write-Host 'Updating DuckyProbe. Your tests and findings stay. Only what is new is downloaded.' } else { Write-Host 'First run: installing the program. About 3 GB to download, then a minute of unpacking.' }
    Write-Host 'You can close this window; opening it again continues.'
    $log = Join-Path $PSScriptRoot 'install.log'
    $ErrorActionPreference = 'Continue'
    $null | & docker compose -f $compose exec -T engine sh /box/install.sh 2>&1 | ForEach-Object { "$_" } | Tee-Object -LiteralPath $log | ForEach-Object { if ($_ -match '^#\d+ \[(.+?)\]') { Write-Host "  $($Matches[1])" } }
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($code -ne 0 -and (Select-String -LiteralPath $log -SimpleMatch 'the download stopped' -Quiet)) { throw 'The download stopped. Check your internet connection, then start again. What is already downloaded is kept.' }
    if ($code -ne 0) { throw "The installation failed. Send this file to the person who gave you the kit: $log" }
  }
}

function Get-UpdateMode {
  $m = ''
  if (Test-Path -LiteralPath $updateFile) { $m = "$(Get-Content -LiteralPath $updateFile -TotalCount 1)".Trim() }
  if ($m -eq 'on' -or $m -eq 'off') { return $m }
  return 'ask'
}

function Set-UpdateMode([string]$Mode) { [IO.File]::WriteAllText($updateFile, $Mode) }

function Get-Version([string]$Text) {
  if ($Text -match '^v(\d+\.\d+\.\d+)( beta)?$') { return [version]$Matches[1] }
  return $null
}

function Get-MyVersion { if (Test-Path -LiteralPath $versionFile) { return "$(Get-Content -LiteralPath $versionFile -TotalCount 1)".Trim() }; return '' }

function Find-Update {
  $mine = Get-MyVersion
  $now = Get-Version $mine
  if (-not $now) { throw 'version.txt is missing or damaged. Download the kit again.' }
  $list = Invoke-RestMethod -Uri $releasesUrl -Headers @{ 'User-Agent' = 'duckyprobe-kit'; Accept = 'application/vnd.github+json' } -TimeoutSec 10 -UseBasicParsing
  $best = $null
  foreach ($r in $list) {
    $v = Get-Version "$($r.tag_name)"
    if ($r.draft -or -not $v -or $v -le $now -or ($r.prerelease -and $mine -notmatch 'beta')) { continue }
    $file = @($r.assets | Where-Object { $_.name -eq 'duckyprobe.zip' })[0]
    if (-not $file -or "$($file.digest)" -notmatch '^sha256:[0-9a-f]{64}$' -or -not "$($file.browser_download_url)".StartsWith($downloadRoot)) { continue }
    if (-not $best -or $v -gt $best.Version) { $best = @{ Version = $v; Tag = "$($r.tag_name)"; Url = "$($file.browser_download_url)"; Sha = "$($file.digest)".Substring(7) } }
  }
  return $best
}

function Get-Sha([string]$Path) {
  $h = [Security.Cryptography.SHA256]::Create()
  $s = [IO.File]::OpenRead($Path)
  try { return [BitConverter]::ToString($h.ComputeHash($s)).Replace('-', '').ToLower() } finally { $s.Dispose(); $h.Dispose() }
}

function Install-Update($New) {
  Write-Host "Downloading $($New.Tag) ..."
  $work = Join-Path $PSScriptRoot '.update'
  if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
  New-Item -ItemType Directory $work | Out-Null
  $zip = Join-Path $work 'duckyprobe.zip'
  $ProgressPreference = 'SilentlyContinue'
  Invoke-WebRequest -Uri $New.Url -OutFile $zip -TimeoutSec 600 -UseBasicParsing
  if ((Get-Sha $zip) -ne $New.Sha) { throw 'The downloaded file is not the one that was published. Nothing was changed.' }
  Add-Type -AssemblyName System.IO.Compression.FileSystem
  $fresh = Join-Path $work 'new'
  [IO.Compression.ZipFile]::ExtractToDirectory($zip, $fresh)
  $from = Join-Path $fresh 'duckyprobe'
  if (Test-Path -LiteralPath $from) { $from = @(Get-ChildItem -LiteralPath $fresh -Force | Where-Object { $_.Name -eq 'duckyprobe' })[0].FullName }
  $label = Join-Path $from 'version.txt'
  if (-not (Test-Path -LiteralPath (Join-Path $from 'duckyprobe.ps1')) -or -not (Test-Path -LiteralPath $label) -or (Get-Version "$(Get-Content -LiteralPath $label -TotalCount 1)".Trim()) -ne $New.Version) { throw 'The downloaded kit is not complete. Nothing was changed.' }
  $old = Join-Path $work 'old'
  $names = @(Get-ChildItem -LiteralPath $from -Recurse -File -Force | ForEach-Object { $_.FullName.Substring($from.Length + 1) } | Sort-Object { $_ -eq 'version.txt' })
  $done = @()
  try {
    foreach ($n in $names) {
      $to = Join-Path $PSScriptRoot $n
      $had = Test-Path -LiteralPath $to
      if ($had -and (Get-Sha $to) -eq (Get-Sha (Join-Path $from $n))) { continue }
      if ($had) {
        $keep = Join-Path $old $n
        New-Item -ItemType Directory -Force (Split-Path $keep) | Out-Null
        Copy-Item -LiteralPath $to $keep
      }
      New-Item -ItemType Directory -Force (Split-Path $to) | Out-Null
      $done += @{ Name = $n; Had = $had }
      Copy-Item -LiteralPath (Join-Path $from $n) $to -Force
    }
  } catch {
    $why = $_.Exception.Message
    foreach ($d in $done) {
      $to = Join-Path $PSScriptRoot $d.Name
      if ($d.Had) { Copy-Item -LiteralPath (Join-Path $old $d.Name) $to -Force -ErrorAction SilentlyContinue } else { Remove-Item -LiteralPath $to -Force -ErrorAction SilentlyContinue }
    }
    throw "The update could not be written, so the old version was put back. $why"
  }
  Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
  Write-Host "Updated to $($New.Tag). Your tests and findings stay." -ForegroundColor Green
}

function Test-BoxRunning {
  if (-not (Get-Command docker -ErrorAction SilentlyContinue)) { return $false }
  $r = Invoke-Docker compose -f $compose ps -q --status running engine
  return [bool]($r.Ok -and $r.Out)
}

function Update-OnStart {
  $mode = Get-UpdateMode
  if ($mode -eq 'off' -or $env:DUCKYPROBE_UPDATED) { return $false }
  try { $new = Find-Update } catch { Write-Host 'Could not look for a new version. Going on with this one.'; return $false }
  if (-not $new) { return $false }
  $running = Test-BoxRunning
  if ($mode -eq 'on') {
    if ($running) { Write-Host "$($new.Tag) is ready. It is installed the next time you start DuckyProbe after 3-stop.cmd."; return $false }
  } else {
    if ([Console]::IsInputRedirected) { return $false }
    Write-Host ''
    Write-Host "A new version is ready: $($new.Tag)"
    if ($running) { Write-Host 'DuckyProbe is running now. Updating interrupts a test that is not finished.' -ForegroundColor Yellow }
    Write-Host '  1 = update now'
    Write-Host '  2 = update now, and always update by itself from now on'
    Write-Host '  3 = not now'
    $n = Read-Choice 'Type a number' 3
    if ($n -eq 3) { return $false }
    if ($n -eq 2) { Set-UpdateMode 'on' }
  }
  try { Install-Update $new; return $true } catch { Write-Host "$_" -ForegroundColor Yellow; Write-Host 'Going on with the version you have.'; return $false }
}

function Show-Update {
  $say = @{ on = 'on: a new version is installed by itself when you open 1-start.cmd'; off = 'off: DuckyProbe never looks for a new version'; ask = 'asks you first when there is a new version' }
  Write-Host "Your version: $(Get-MyVersion)"
  Write-Host "Automatic update: $($say[(Get-UpdateMode)])"
  Write-Host ''
  Write-Host '  1 = turn it on'
  Write-Host '  2 = turn it off'
  Write-Host '  3 = ask me first'
  Write-Host '  4 = look for a new version now'
  $n = Read-Choice 'Type a number' 4
  if ($n -lt 4) {
    $mode = @('on', 'off', 'ask')[$n - 1]
    Set-UpdateMode $mode
    Write-Host "Automatic update: $($say[$mode])"
    return
  }
  $new = Find-Update
  if (-not $new) { Write-Host 'You have the newest version.'; return }
  Write-Host "A new version is ready: $($new.Tag)"
  if (Test-BoxRunning) { Write-Host 'DuckyProbe is running now. Updating interrupts a test that is not finished.' -ForegroundColor Yellow }
  if ((Read-Choice '1 = update now, 2 = not now' 2) -eq 2) { return }
  Install-Update $new
  Write-Host 'Open 1-start.cmd to finish the update.'
}

switch ($Action) {
  'update' { Show-Update }
  'start' {
    if (Update-OnStart) {
      $env:DUCKYPROBE_UPDATED = '1'
      & powershell -NoProfile -ExecutionPolicy Bypass -File $PSCommandPath start
      exit $LASTEXITCODE
    }
    Start-Box
    $s = Wait-Panel
    if (-not $s.initialized) {
      Write-Host ''
      Write-Host 'Choose your own password for the DuckyProbe web page (at least 12 characters)'
      while ($true) {
        $a = Read-Secret 'New password'
        $b = Read-Secret 'Type it again'
        if ($a -ceq $b -and "$a".Length -ge 12 -and [Text.Encoding]::UTF8.GetByteCount("$a") -le 72) { break }
        Write-Host 'The two do not match, or the password is too short or too long (12 to 72 English characters). Try again.'
        if ([Console]::IsInputRedirected) { throw 'This password cannot be used' }
      }
      $ai = Read-Ai
      $m = (Invoke-Box docker compose logs --no-log-prefix artex).Out | Select-String 'Setup token for the /setup page: *(\S+)' | Select-Object -Last 1
      if (-not $m) { throw 'Could not find the setup token' }
      $token = (Invoke-Api POST '/api/auth/init' @{ password = $a; setup_token = $m.Matches[0].Groups[1].Value } $null).token
      Save-Key $token $ai
    } elseif (-not (Invoke-Box test -f /opt/artex/.keyset).Ok) {
      Write-Host 'The AI is not set up yet'
      $token = Get-Login
      Save-Key $token (Read-Ai)
    }
    if (-not [Console]::IsInputRedirected) { Start-Process $base }
    Write-Host "Ready: $base"
  }
  'key' {
    Start-Box
    Wait-Panel | Out-Null
    $token = Get-Login
    Save-Key $token (Read-Ai)
  }
  'test' {
    Start-Box
    Wait-Panel | Out-Null
    if (-not (Invoke-Box test -f /opt/artex/.keyset).Ok) { throw 'The AI is not set up yet. Run 1-start.cmd first.' }
    $token = Get-Login
    $url = "$(Read-Line 'Link of the site to test (just press Enter = practice shop on your own PC)')".Trim()
    $note = ''
    if (-not $url) {
      $url = "http://$(Get-LabNet).10:8080/"
      $note = 'Mock shop made for practice. Test account: demo / demo1234.'
    } else {
      if ($url -notmatch '^https?://') { $url = "https://$url" }
      $u = $null
      if (-not [Uri]::TryCreate($url, [UriKind]::Absolute, [ref]$u)) { throw 'This link is not valid' }
      if ($u.UserInfo) { throw 'Do not put a password in the link: it would be sent to the AI.' }
      $h = $u.IdnHost
      if ($u.HostNameType -eq 'IPv4') {
        if ($h -match '^(0|10|127)\.|^192\.168\.|^169\.254\.|^172\.(1[6-9]|2\d|3[01])\.|^100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.|^(22[4-9]|2[3-5]\d)\.') { throw 'Machines on a local network cannot be tested, only sites that are open on the internet.' }
      } elseif ($u.HostNameType -ne 'Dns' -or $h -notmatch '\.' -or $h -match '\.(local|localhost|internal|lan|test)$') { throw 'Only sites that are open on the internet can be tested, for example https://example.com' }
      $b = New-Object UriBuilder $u
      $b.Host = $h
      $b.Fragment = ''
      $url = $b.Uri.AbsoluteUri
      Write-Host "Scope: $h, every port, and all its subdomains"
      $yes = Read-Line "Is $url your own site, or do you have the owner's written permission? Type YES to confirm"
      if ($yes -cne 'YES') { throw 'Cancelled. Nothing was tested.' }
    }
    $u = [Uri]$url
    $isIp = $u.HostNameType -eq 'IPv4'
    $kind = if ($isIp) { 'exact_ip' } else { 'exact_domain' }
    $scope = if ($isIp) { 'ip' } else { 'subdomain' }
    $body = @{
      name = "test: $($u.Host)"
      description = "Authorised test of one system only: $url . Stay on this host and port. No denial of service, no data deletion. For word lists and many-value probes use ffuf, never a shell loop that starts curl once per value; keep every command under 60 seconds. Inside commands, comments, payloads and headers write no other host name or IP address (no 127.0.0.1, localhost, example or attacker hosts): a command with such a name is refused. $note"
      goal = "Target: $url only. Objective: find the security weaknesses of this system. Success: each weakness is proven by the exact request and the response that shows the harm."
      timeout_seconds = 3600
      turbo = $false
      target_gate = $true
      intercept_rules = @(@{ enabled = $true; action = 'allow'; kind = $kind; pattern = $u.Host; note = 'confirmed by the user' })
    }
    $t = Invoke-Api POST '/api/tasks' $body $token
    $id = if ($t.id) { $t.id } elseif ($t.task_id) { $t.task_id } else { $t.task.id }
    if (-not $id) { throw 'DuckyProbe did not return a task number' }
    try { Invoke-Api POST "/api/tasks/$id/scope" @{ kind = $scope; value = $u.Host; reason = 'confirmed by the user' } $token | Out-Null }
    catch { Invoke-Api POST "/api/tasks/$id/control" @{ action = 'pause' } $token | Out-Null; throw "Could not set the scope. Task $id is paused." }
    Write-Host "Task $id started on $url, at most 1 hour. See the results at $base"
    if (-not [Console]::IsInputRedirected) { Start-Process $base }
  }
  'stop' {
    Assert-Ok (Invoke-Docker compose -f $compose stop)
    Write-Host 'DuckyProbe is stopped. An unfinished task continues the next time you start it, if its time is not used up.'
  }
}
if (-not [Console]::IsInputRedirected) { Read-Host 'Press Enter to close this window' | Out-Null }
