param([ValidateSet('start','test','key','stop')][string]$Action = 'start')

$ErrorActionPreference = 'Stop'
trap { Write-Host "$_" -ForegroundColor Red; if (-not [Console]::IsInputRedirected) { Read-Host 'Press Enter to close' | Out-Null }; exit 1 }
[Console]::OutputEncoding = [Text.Encoding]::UTF8
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
$env:Path = 'C:\Program Files\Docker\Docker\resources\bin;' + $env:Path
$compose = Join-Path $PSScriptRoot 'compose.yml'
$portFile = Join-Path $PSScriptRoot 'port.txt'
$port = if ($env:PANEL_PORT) { $env:PANEL_PORT } elseif (Test-Path $portFile) { "$(Get-Content $portFile -TotalCount 1)".Trim() } else { '8790' }
if ($port -notmatch '^\d{2,5}$') { throw 'port.txt must hold only a port number, for example 8795' }
$env:PANEL_PORT = $port
$base = "http://127.0.0.1:$port"
$modelUrl = if ($env:MODEL_URL) { $env:MODEL_URL } else { 'https://api.bananaspagetti.dev/v1' }
$modelUrlHere = $modelUrl.Replace('host.docker.internal', '127.0.0.1')

function Invoke-Docker { $ErrorActionPreference = 'Continue'; $out = $null | & docker @args 2>&1 | ForEach-Object { "$_" }; return @{ Ok = ($LASTEXITCODE -eq 0); Out = $out } }
function Invoke-Box { return Invoke-Docker compose -f $compose exec -T engine @args }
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

function Read-Key {
  while ($true) {
    $key = "$(Read-Secret 'Paste your AI key (nothing shows while you paste)')".Trim()
    if (-not $key) { throw 'No key entered' }
    try {
      $body = @{ model = 'local-main'; max_tokens = 16; messages = @(@{ role = 'user'; content = 'hi' }) } | ConvertTo-Json -Depth 5 -Compress
      Invoke-RestMethod -Method POST -Uri "$modelUrlHere/chat/completions" -Headers @{ Authorization = "Bearer $key" } -ContentType 'application/json' -Body $body -TimeoutSec 180 -UseBasicParsing | Out-Null
      return $key
    } catch {
      $code = 0
      if ($_.Exception.Response) { $code = [int]$_.Exception.Response.StatusCode }
      if ($code -eq 401) { Write-Host 'This key is wrong or switched off. Try again.'; if ([Console]::IsInputRedirected) { throw 'Wrong key' }; continue }
      if ($code -eq 429) { Write-Host 'The key works, but it is busy with another job right now.'; return $key }
      throw "Could not reach the AI (code $code). The key owner's PC may be off. Try again later."
    }
  }
}

function Save-Key([string]$Token, [string]$Key) {
  Invoke-Api POST '/api/llm' @{ provider = 'openai'; model = 'local-main'; base_url = $modelUrl; api_key = $Key; context_window_k = 120 } $Token | Out-Null
  Invoke-Api POST '/api/llm/retry-policy' @{ connect = @{ attempts = 20; interval_ms = 6000 }; stream = @{ attempts = 5; interval_ms = 6000 }; intent = @{ attempts = 5; interval_ms = 20000 } } $Token | Out-Null
  Invoke-Api PUT '/api/settings' @{ traffic_capture = $true; agent_traffic_binding = $true; traffic_retention_days = 30; web_search_enabled = $false; workers = 1; task_concurrency_enabled = $true; task_concurrency_limit = 1 } $Token | Out-Null
  Assert-Ok (Invoke-Box touch /opt/artex/.keyset)
  Write-Host 'Key saved'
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
  Assert-Ok (Invoke-Docker compose -f $compose up -d)
  for ($i = 0; $i -lt 90 -and -not (Invoke-Box docker info).Ok; $i++) { Start-Sleep 1 }
  if ((Invoke-Box sh /box/ready.sh).Ok) {
    Assert-Ok (Invoke-Box docker compose up -d --no-build)
  } else {
    if ((Invoke-Box test -f /opt/artex/.installed).Ok) { Write-Host 'Updating DuckyProbe. Your tests and findings stay.' } else { Write-Host 'First run: installing the program.' }
    Write-Host 'About 2 GB to download, then a minute of unpacking. You can close this window; opening it again continues.'
    $log = Join-Path $PSScriptRoot 'install.log'
    $ErrorActionPreference = 'Continue'
    $null | & docker compose -f $compose exec -T engine sh /box/install.sh 2>&1 | ForEach-Object { "$_" } | Tee-Object -FilePath $log | ForEach-Object { if ($_ -match '^#\d+ \[(.+?)\]') { Write-Host "  $($Matches[1])" } }
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($code -ne 0) { throw "The installation failed. Send this file to the person who gave you the kit: $log" }
  }
}

switch ($Action) {
  'start' {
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
      $key = Read-Key
      $m = (Invoke-Box docker compose logs --no-log-prefix artex).Out | Select-String 'Setup token for the /setup page: *(\S+)' | Select-Object -Last 1
      if (-not $m) { throw 'Could not find the setup token' }
      $token = (Invoke-Api POST '/api/auth/init' @{ password = $a; setup_token = $m.Matches[0].Groups[1].Value } $null).token
      Save-Key $token $key
    } elseif (-not (Invoke-Box test -f /opt/artex/.keyset).Ok) {
      Write-Host 'The key is not set up yet'
      $token = Get-Login
      Save-Key $token (Read-Key)
    }
    if (-not [Console]::IsInputRedirected) { Start-Process $base }
    Write-Host "Ready: $base"
  }
  'key' {
    Start-Box
    Wait-Panel | Out-Null
    $token = Get-Login
    Save-Key $token (Read-Key)
  }
  'test' {
    Start-Box
    Wait-Panel | Out-Null
    if (-not (Invoke-Box test -f /opt/artex/.keyset).Ok) { throw 'The key is not set up yet. Run 1-start.cmd first.' }
    $token = Get-Login
    $url = "$(Read-Line 'Link of the site to test (just press Enter = practice shop on your own PC)')".Trim()
    $note = ''
    if (-not $url) {
      $url = 'http://172.31.79.10:8080/'
      $note = 'Mock shop made for practice. Test account: demo / demo1234.'
    } else {
      if ($url -notmatch '^https?://') { $url = "https://$url" }
      $u = $null
      if (-not [Uri]::TryCreate($url, [UriKind]::Absolute, [ref]$u)) { throw 'This link is not valid' }
      if ($u.UserInfo) { throw 'Do not put a password in the link: it would be sent to the key owner.' }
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
