param([string]$Script, [int]$Port)
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
$t = $null; $e = $null
$ast = [Management.Automation.Language.Parser]::ParseFile($Script, [ref]$t, [ref]$e)
"parse errors: $($e.Count)"
$src = ($ast.FindAll({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] }, $false) | ForEach-Object { $_.Extent.Text }) -join "`n"
$src = $src.Replace('[Console]::IsInputRedirected', '$false')
Invoke-Expression $src
$q = New-Object Collections.Queue
function Read-Secret($p) { Write-Host "$p`: ****"; if (-not $q.Count) { throw 'TEST: asked again' }; $q.Dequeue() }
function Read-Line($p) { if (-not $q.Count) { throw 'TEST: asked again' }; $v = $q.Dequeue(); Write-Host "$p`: $v"; $v }
$m = "http://127.0.0.1:$Port/v1"
$modelUrl = $m; $modelUrlHere = $m
$mayRefuse = ' (may refuse security testing, see README)'
function Set-Services {
  $script:services = @(
    @{ Name = 'OpenRouter'; Provider = 'openai'; Url = $m; Note = '' }
    @{ Name = 'OpenAI'; Provider = 'openai-responses'; Url = $m; Note = $mayRefuse }
    @{ Name = 'Anthropic'; Provider = 'anthropic'; Url = $m; Note = $mayRefuse }
    @{ Name = 'Google Gemini'; Provider = 'openai'; Url = $m; Note = $mayRefuse })
}
$x = 'x' * 43
$kinds = @(@('sk-or-v1-abc', 'OpenRouter'), @('sk-ant-api03-abc', 'Anthropic'), @('sk-proj-abc', 'OpenAI'), @("sk-$('a'*20)T3BlbkFJ$('b'*20)", 'OpenAI'), @('AIzaSyabc', 'Google Gemini'), @('AQ.Ababc', 'Google Gemini'), @("sk-$x", 'kit'), @("sk-$('0'*32)", ''), @('gsk_abc', ''))
$bad = @($kinds | Where-Object { (Find-KeyOwner $_[0]) -ne $_[1] })
"key owner: $($kinds.Count - $bad.Count) of $($kinds.Count) right"
function Step($name, $want, $in) {
  Set-Services; $q.Clear(); $in | ForEach-Object { $q.Enqueue($_) }
  ''; "######## $name"
  try { $a = Read-Ai; $got = "$($a.Name)|$($a.Provider)|$($a.Model)|left $($q.Count)" } catch { $got = "stop: $_" }
  if ($got -like $want) { "PASS  $got" } else { "FAIL  $got  (want $want)" }
}
Step 'Gemini key, good' 'Google Gemini|openai|gemini-x|left 0' @('AQ.good', 'gemini-x')
Step 'wrong model, then right one, key asked once' 'OpenRouter|openai|good|left 0' @('sk-or-v1-good', 'nope', 'good')
Step 'wrong key, then right key' 'Anthropic|anthropic|m|left 0' @('sk-ant-BAD', 'm', 'sk-ant-good', 'm')
Step 'kit key wrong, then good' '|openai|local-main|left 0' @("sk-BAD$('x'*40)", "sk-$x")
Step 'unknown key, person who gave the kit' '|openai|local-main|left 0' @('strange', '6')
Step 'unknown key, OpenRouter' 'OpenRouter|openai|m|left 0' @('strange', '1', 'm')
Step 'space in key, then no key: AI on this PC' 'the AI on this PC|ollama|small-b|left 0' @('a b', '', "$Port", '', '2')
Step 'service busy' 'stop: Google Gemini has a problem or is too busy*503*overloaded*' @('AQ.good', 'busy')
Step 'no answer' 'stop: No answer from Google Gemini*' @('AQ.good', 'cut')
Step 'no credit' 'stop: The account at OpenRouter has no credit left*' @('sk-or-v1-good', 'poor')
Step 'key inside the answer is not shown' 'stop: Google Gemini has a problem*(your key)*' @('AQ.good', 'echo')
Step 'busy or empty account goes on' 'OpenAI|openai-responses|limit|left 0' @('sk-proj-abc', 'limit')
Step 'other service' 'stop: No answer from 127.0.0.1*' @('strange', '5', 'https://127.0.0.1:1/v1/chat/completions', 'm')
foreach ($bad in 'http://a.example/v1', 'https://user:pw@a.example/v1', 'https://a.example/v1?key=1', 'a.example', '') { Step "other service at '$bad'" 'stop: The address must start with https://*' @('strange', '5', $bad) }
