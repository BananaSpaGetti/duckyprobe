import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { after, test } from 'node:test'

const kit = resolve(import.meta.dirname, '..')
const shell = 'C:/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
const undo = []
after(() => undo.forEach((f) => f()))

async function serve(reply) {
  const calls = []
  const s = createServer((q, r) => {
    let b = ''
    q.on('data', (d) => (b += d)).on('end', () => {
      const body = b ? JSON.parse(b) : null
      calls.push({ at: `${q.method} ${q.url}`, body, key: q.headers.authorization ?? q.headers['x-api-key'] ?? '' })
      const [code, out] = reply(`${q.method} ${q.url}`, body, q.headers) ?? [404, { error: { message: 'no such page' } }]
      r.writeHead(code, { 'content-type': 'application/json' })
      r.end(JSON.stringify(out))
    })
  })
  await new Promise((r) => s.listen(0, '127.0.0.1', r))
  undo.push(() => (s.close(), s.closeAllConnections()))
  return { port: s.address().port, calls, asked: (at) => calls.filter((c) => c.at === at) }
}

const READY = [['ps -q', 0, 'abc\n'], ['logs', 0, 'Setup token for the /setup page: tok-1 x\n']]

function panel(more = () => undefined) {
  return serve((at, body, head) => more(at, body, head) ?? {
    'GET /api/auth/status': [200, { initialized: true }],
    'POST /api/auth/init': [200, { token: 'T' }],
    'POST /api/auth/login': body?.password === 'right password' ? [200, { token: 'T' }] : [401, {}],
    'POST /api/llm': [200, {}],
    'POST /api/llm/models': [200, { ok: true }],
    'POST /api/llm/retry-policy': [200, {}],
    'PUT /api/settings': [200, {}],
    'POST /api/tasks': [200, { id: 7 }],
    'POST /api/tasks/7/scope': [200, {}],
    'POST /api/tasks/7/control': [200, {}],
  }[at])
}

function folder(name = 'kit ทดสอบ (1)') {
  const top = mkdtempSync(join(tmpdir(), 'dp-kit-'))
  undo.push(() => rmSync(top, { recursive: true, force: true }))
  const dir = join(top, name)
  mkdirSync(join(top, 'bin'))
  mkdirSync(dir)
  const real = readFileSync(join(kit, 'duckyprobe.ps1'), 'utf8')
  const change = (text, from, to) => (assert.equal(text.split(from).length, 2, from), text.replace(from, () => to))
  let mine = change(real, "$env:Path = 'C:\\Program Files\\Docker\\Docker\\resources\\bin;' + $env:Path", '[Console]::InputEncoding = New-Object Text.UTF8Encoding $false')
  mine = change(mine, 'Join-Path $env:ProgramFiles', "Join-Path 'C:\\nothing'")
  writeFileSync(join(dir, 'duckyprobe.ps1'), mine)
  for (const f of ['compose.yml', 'version.txt', 'README.txt']) writeFileSync(join(dir, f), readFileSync(join(kit, f)))
  writeFileSync(join(top, 'bin/docker.cmd'), `@"${process.execPath}" "${join(import.meta.dirname, 'fake-docker.mjs')}" %*\r\n`)
  const run = (action, { rules = READY, input = [], port, env = {}, docker = true } = {}) => {
    writeFileSync(join(top, 'docker.json'), JSON.stringify(rules))
    writeFileSync(join(top, 'docker.log'), '')
    const path = `${docker ? join(top, 'bin') + ';' : ''}C:\\Windows\\System32;C:\\Windows\\System32\\WindowsPowerShell\\v1.0`
    const all = { ...process.env }
    for (const k of Object.keys(all)) if (/^(path|panel_port|model_url|model_port|psmodulepath|duckyprobe_updated)$/i.test(k)) delete all[k]
    const p = spawn(shell, ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', join(dir, 'duckyprobe.ps1'), action], { env: { ...all, Path: path, FAKE_DOCKER: top, DUCKYPROBE_UPDATED: '1', ...(port ? { PANEL_PORT: String(port) } : {}), ...env } })
    const late = setTimeout(() => p.kill(), 60000)
    p.stdin.on('error', () => {})
    p.stdin.end(input.map((l) => l + '\n').join(''))
    return new Promise((done) => {
      let out = ''
      p.stdout.on('data', (d) => (out += d))
      p.stderr.on('data', (d) => (out += d))
      p.on('close', (code) => clearTimeout(late) || done({ code, out, log: readFileSync(join(top, 'docker.log'), 'utf8') }))
    })
  }
  return { dir, top, run, write: (f, t) => writeFileSync(join(dir, f), t), read: (f) => readFileSync(join(dir, f), 'utf8'), has: (f) => existsSync(join(dir, f)) }
}

test('first start: installs, sets the password and saves an AI on this PC', async () => {
  const web = await panel((at) => (at === 'GET /api/auth/status' ? [200, { initialized: false }] : undefined))
  const ai = await serve((at, body) => at === 'GET /v1/models' ? [200, { data: [{ id: 'small' }, { id: 'big' }] }] : at === 'POST /v1/chat/completions' && body.model === 'big' ? [200, {}] : at === 'GET /api/ps' ? [200, { models: [{ model: 'big', name: 'big', context_length: 100000 }] }] : undefined)
  const k = folder()
  const r = await k.run('start', { port: web.port, input: ['twelve chars!', 'twelve chars!', '', String(ai.port), '', '2'], rules: [...READY, ['ready.sh', 1], ['test -f /opt/artex/.installed', 1], ['install.sh', 0, '#0 [downloading part 1 of 4]\n']] })
  assert.equal(r.code, 0, r.out)
  assert.match(r.out, /First run: installing[^]*downloading part 1 of 4[^]*Saved[^]*Ready: http/)
  assert.deepEqual(web.asked('POST /api/auth/init')[0].body, { password: 'twelve chars!', setup_token: 'tok-1' })
  assert.deepEqual(web.asked('POST /api/llm')[0].body, { provider: 'ollama', model: 'big', base_url: `http://host.docker.internal:${ai.port}/v1`, api_key: null, context_window_k: 93 })
  assert.equal(web.asked('PUT /api/settings').length, 1)
  assert.match(r.log, new RegExp(`local-ai.sh ${ai.port}\\n`))
  assert.match(r.log, /touch \/opt\/artex\/\.keyset/)
  assert.match(k.read('install.log').replaceAll('\0', ''), /part 1 of 4/)
  assert.ok(!r.out.includes('twelve chars!'))
})

test('a password that is short or typed differently is refused before anything is saved', async () => {
  const web = await panel((at) => (at === 'GET /api/auth/status' ? [200, { initialized: false }] : undefined))
  const k = folder()
  for (const two of [['short', 'short'], ['twelve chars!', 'twelve chars?'], ['ก'.repeat(25), 'ก'.repeat(25)], ['', '']]) {
    const r = await k.run('start', { port: web.port, input: two })
    assert.equal(r.code, 1)
    assert.match(r.out, /12 to 72 English characters/)
  }
  assert.equal(web.asked('POST /api/auth/init').length, 0)
})

test('a later start only starts, an unfinished key is asked for', async () => {
  const web = await panel()
  const k = folder('kit (2)')
  k.write('port.txt', String(web.port))
  k.write('.env', 'KIT_NAME=x\nLAB_NET=10.79.31\n')
  let r = await k.run('start')
  assert.equal(r.code, 0, r.out)
  assert.match(r.out, new RegExp(`Ready: http://127\\.0\\.0\\.1:${web.port}`))
  assert.doesNotMatch(r.log, /install\.sh/)
  assert.match(r.log, /docker compose up -d --no-build/)
  r = await k.run('start', { rules: [...READY, ['test -f /opt/artex/.keyset', 1]], input: ['wrong'] })
  assert.equal(r.code, 1)
  assert.match(r.out, /Wrong password/)
})

test('too many wrong passwords and an odd answer are said plainly', async () => {
  for (const [code, words] of [[429, /Too many wrong passwords/], [500, /Could not sign in \(code 500\)/]]) {
    const web = await panel((at) => (at === 'POST /api/auth/login' ? [code, {}] : undefined))
    const r = await folder().run('key', { port: web.port, input: ['x'] })
    assert.equal(r.code, 1)
    assert.match(r.out, words)
  }
})

test('what is missing on the PC is named', async () => {
  const web = await panel()
  const k = folder()
  let r = await k.run('start', { port: web.port, docker: false })
  assert.equal(r.code, 1)
  assert.match(r.out, /Docker Desktop is not installed/)
  r = await k.run('start', { port: web.port, rules: [['info', 1]] })
  assert.match(r.out, /Open Docker Desktop yourself/)
  r = await k.run('start', { port: web.port, rules: [] })
  assert.match(r.out, new RegExp(`Port ${web.port} is used by another program\\. Create port\\.txt`))
  assert.doesNotMatch(r.log, /up -d/)
  r = await k.run('start', { port: web.port, rules: [...READY, ['up -d', 1, '', 'no memory left']] })
  assert.match(r.out, /no memory left/)
  r = await k.run('start', { port: web.port, rules: [...READY, ['ready.sh', 1], ['install.sh', 1, 'boom\n']] })
  assert.equal(r.code, 1)
  assert.match(r.out, /Updating DuckyProbe\. Your tests and findings stay\.[^]*The installation failed\. Send this file/)
  assert.match(k.read('install.log').replaceAll('\0', ''), /boom/)
  r = await k.run('start', { port: web.port, rules: [...READY, ['ready.sh', 1], ['install.sh', 1, '#0 [connection problem, trying again]\n#0 [connection problem, the download stopped, start again to go on]\n']] })
  assert.equal(r.code, 1)
  assert.match(r.out, /Check your internet connection/)
  assert.doesNotMatch(r.out, /Send this file/)
})

test('a folder name with square brackets works', async () => {
  const web = await panel()
  const k = folder('kit [1]')
  k.write('port.txt', String(web.port))
  k.write('.env', 'LAB_NET=10.79.31\n')
  const r = await k.run('test', { input: ['right password', ''], rules: [...READY, ['ready.sh', 1], ['install.sh', 0, 'x\n']] })
  assert.equal(r.code, 0, r.out)
  assert.match(web.asked('POST /api/tasks')[0].body.goal, /10\.79\.31\.10/)
  assert.ok(k.has('install.log'))
})

test('port.txt must hold a port'
, async () => {
  const k = folder()
  for (const bad of ['', 'abc', '8 795', '123456', '99999', '-1', '0', '00']) {
    k.write('port.txt', bad)
    const r = await k.run('stop')
    assert.equal(r.code, 1, bad)
    assert.match(r.out, /port\.txt must hold only a port number/, bad)
  }
})

test('a taken network address is replaced and the practice shop follows', async () => {
  const web = await panel()
  const k = folder()
  k.write('.env', 'KIT_NAME=x\n')
  const r = await k.run('test', { port: web.port, input: ['right password', ''], rules: [...READY, ['compose.yml up -d', 1, '', 'Pool overlaps with other one', 2]] })
  assert.equal(r.code, 0, r.out)
  assert.equal(k.read('.env'), 'KIT_NAME=x\nLAB_NET=172.29.79\n')
  const task = web.asked('POST /api/tasks')[0].body
  assert.match(task.goal, /^Target: http:\/\/172\.29\.79\.10:8080\/ only/)
  assert.deepEqual(task.intercept_rules, [{ enabled: true, action: 'allow', kind: 'exact_ip', pattern: '172.29.79.10', note: 'confirmed by the user' }])
  assert.deepEqual(web.asked('POST /api/tasks/7/scope')[0].body, { kind: 'ip', value: '172.29.79.10', reason: 'confirmed by the user' })
})

test('own site: only after YES, with its own name as the scope', async () => {
  const web = await panel()
  const k = folder()
  let r = await k.run('test', { port: web.port, input: ['right password', 'shop.example.com/a?b=1#c', 'YES'] })
  assert.equal(r.code, 0, r.out)
  assert.match(r.out, /Task 7 started on https:\/\/shop\.example\.com\/a\?b=1, at most 1 hour/)
  r = await k.run('test', { port: web.port, input: ['right password', 'https://ร้าน.example.com/', 'YES'] })
  assert.equal(r.code, 0, r.out)
  assert.deepEqual(web.asked('POST /api/tasks/7/scope').map((c) => [c.body.kind, c.body.value]), [['subdomain', 'shop.example.com'], ['subdomain', new URL('https://ร้าน.example.com').hostname]])
  for (const no of ['yes', '', 'no']) {
    r = await k.run('test', { port: web.port, input: ['right password', 'example.com', no] })
    assert.equal(r.code, 1)
    assert.match(r.out, /Cancelled\. Nothing was tested/)
  }
  assert.equal(web.asked('POST /api/tasks').length, 2)
})

test('addresses that cannot be tested are refused', async () => {
  const web = await panel()
  const k = folder()
  const cases = [['http://192.168.1.5/', /local network/], ['10.0.0.1', /local network/], ['172.31.0.1', /local network/], ['100.64.0.1', /local network/], ['127.0.0.1:8080', /local network/], ['http://[::1]/', /open on the internet/], ['localhost', /open on the internet/], ['printer.local', /open on the internet/], ['https://user:pw@example.com', /Do not put a password in the link/], ['http://', /not valid/], ['a b', /not valid/]]
  const all = await Promise.all(cases.map(([link]) => folder().run('test', { port: web.port, input: ['right password', link] })))
  all.forEach((r, i) => {
    assert.equal(r.code, 1, cases[i][0])
    assert.match(r.out, cases[i][1], cases[i][0])
  })
  assert.equal(web.asked('POST /api/tasks').length, 0)
  const r = await k.run('test', { port: web.port, input: ['right password'], rules: [...READY, ['.keyset', 1]] })
  assert.match(r.out, /The AI is not set up yet\. Run 1-start\.cmd first/)
})

test('a task without its limit is paused', async () => {
  const web = await panel((at) => (at.endsWith('/scope') ? [500, {}] : undefined))
  const r = await folder().run('test', { port: web.port, input: ['right password', ''] })
  assert.equal(r.code, 1)
  assert.match(r.out, /Could not set the scope\. Task 7 is paused/)
  assert.deepEqual(web.asked('POST /api/tasks/7/control')[0].body, { action: 'pause' })
})

test('stop says that it stopped, or why not', async () => {
  const k = folder()
  let r = await k.run('stop')
  assert.equal(r.code, 0)
  assert.match(r.out, /DuckyProbe is stopped/)
  assert.match(r.log, /compose -f .*compose\.yml stop/)
  r = await k.run('stop', { rules: [['stop', 1, '', 'daemon is not running']] })
  assert.equal(r.code, 1)
  assert.match(r.out, /daemon is not running/)
})

test('a local AI that is off, small or behind a wall is explained', async () => {
  const web = await panel((at) => (at === 'POST /api/llm/models' ? [200, { ok: false, error: 'blocked' }] : undefined))
  let size = 4096
  const ai = await serve((at) => at === 'GET /v1/models' ? [200, { data: [{ id: 'm' }] }] : at === 'GET /api/ps' ? [200, { models: [{ model: 'm', name: 'm', context_length: size }] }] : [200, {}])
  const go = (...input) => folder().run('key', { port: web.port, input: ['right password', '', ...input] })
  assert.match((await go('1')).out, /port must be a number/)
  assert.match((await go('77777')).out, /port must be a number/)
  assert.match((await go('11', '', 'm')).out, /Nothing answers on port 11 of this PC/)
  assert.match((await go(ai.port, '32', '1')).out, /number of 64 or more/)
  assert.match((await go(ai.port, '', '1')).out, /context of only 4096 tokens/)
  assert.match((await go(ai.port, '', '')).out, /No model name entered/)
  size = 128000
  assert.match((await go(ai.port, '', '1')).out, /the box cannot reach it: blocked/)
  assert.equal(web.asked('POST /api/llm').length, 0)
})

test('a key of the person who gave the kit is checked there', async () => {
  const web = await panel()
  const ai = await serve((at, body, head) => (head.authorization.includes('BAD') ? [401, {}] : head.authorization.includes('BUSY') ? [429, {}] : head.authorization.includes('OFF') ? [530, {}] : [200, {}]))
  const env = { MODEL_URL: `http://127.0.0.1:${ai.port}/v1` }
  const key = (s) => `sk-${s}${'x'.repeat(43 - s.length)}`
  const go = (k) => folder().run('key', { port: web.port, env, input: ['right password', k] })
  let r = await go(key('good'))
  assert.equal(r.code, 0, r.out)
  assert.deepEqual(web.asked('POST /api/llm')[0].body, { provider: 'openai', model: 'local-main', base_url: env.MODEL_URL, api_key: key('good'), context_window_k: 120 })
  assert.match(r.log, /local-ai\.sh off/)
  r = await go(key('BUSY'))
  assert.equal(r.code, 0)
  assert.match(r.out, /works, but it is busy/)
  assert.match((await go(key('BAD'))).out, /did not accept this key/)
  assert.match((await go(key('OFF'))).out, /Could not reach the AI \(code 530\)/)
  assert.ok(!r.out.includes(key('BUSY')))
})

test('each cmd file runs its own step from a folder with spaces and Thai', async () => {
  const k = folder('my & kit ทดสอบ')
  k.write('duckyprobe.ps1', 'param($a)\r\n"step $a"\r\nexit 3\r\n')
  for (const [file, step] of [['1-start.cmd', 'start'], ['2-test.cmd', 'test'], ['3-stop.cmd', 'stop'], ['4-key.cmd', 'key'], ['5-update.cmd', 'update']]) {
    writeFileSync(join(k.dir, file), readFileSync(join(kit, file)))
    const p = spawn('cmd.exe', ['/d', '/c', `.\\${file}`], { cwd: k.dir })
    let out = ''
    p.stdout.on('data', (d) => (out += d))
    await new Promise((r) => p.on('close', r))
    assert.equal(out.trim(), `step ${step}`, file)
  }
})

async function script(mock, mockArgs, file, args) {
  const m = spawn(process.execPath, [join(import.meta.dirname, mock), ...mockArgs])
  undo.push(() => m.kill())
  const port = await new Promise((r) => m.stdout.once('data', (d) => r(String(d).trim())))
  const p = spawn(shell, ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', join(import.meta.dirname, file), ...args, '-Port', port], { stdio: ['ignore', 'pipe', 'pipe'] })
  let out = ''
  p.stdout.on('data', (d) => (out += d))
  p.stderr.on('data', (d) => (out += d))
  await new Promise((r) => p.on('close', r))
  m.kill()
  assert.match(out, /parse errors: 0/)
  assert.doesNotMatch(out, /FAIL|Exception|CategoryInfo/)
  return out
}

test('the questions about the AI and its key', async () => {
  const out = await script('kit-mock-ai.mjs', [], 'kit-menu.test.ps1', ['-Script', join(kit, 'duckyprobe.ps1')])
  assert.match(out, /key owner: 9 of 9 right/)
  assert.equal(out.match(/^PASS/gm).length, 18, out)
})

test('the update of the kit', async () => {
  const work = join(folder().top, 'work ทดสอบ')
  mkdirSync(join(work, 'web'), { recursive: true })
  const out = await script('kit-update-mock.mjs', [join(work, 'web')], 'kit-update.test.ps1', ['-Kit', kit, '-Work', work])
  assert.match(out, /failed: 0/)
  assert.equal(out.match(/^PASS/gm).length, 20, out)
})
