import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { after, test } from 'node:test'

const kit = resolve(import.meta.dirname, '..')
const bash = process.env.GIT_BASH ?? 'C:/Program Files/Git/usr/bin/sh.exe'
const made = []
after(() => made.forEach((d) => rmSync(d, { recursive: true, force: true })))
const sha = (data) => createHash('sha256').update(data).digest('hex')
const unix = (p) => p.replaceAll('\\', '/').replace(/^([A-Za-z]):/, (_, d) => `/${d.toLowerCase()}`)

function box() {
  const dir = mkdtempSync(join(tmpdir(), 'dp-box-'))
  made.push(dir)
  const at = (p) => join(dir, p)
  for (const d of ['box', 'app', 'src', 'bin', 'zip/duckyprobe/data-model']) mkdirSync(at(d), { recursive: true })
  const local = (t) => t.replaceAll('/opt/artex', `${unix(dir)}/app`).replaceAll('/box/', `${unix(dir)}/box/`).replaceAll('/src/', `${unix(dir)}/src/`)
  for (const f of readdirSync(join(kit, 'box'))) writeFileSync(at(`box/${f}`), local(readFileSync(join(kit, 'box', f), 'utf8').replaceAll('\r\n', '\n')))
  const stub = (name, body) => {
    writeFileSync(at(`bin/${name}`), `#!/bin/sh\necho "${name} $*" >> "$LOG"\n${body}\n`)
    chmodSync(at(`bin/${name}`), 0o755)
  }
  stub('flock', 'exit 0')
  stub('sleep', 'exit 0')
  stub('unzip', '"/c/Windows/System32/tar.exe" -xf "$(cygpath -w "$2")" -C "$(cygpath -w "$4")"')
  stub('getent', 'case "$2" in host.docker.internal) echo "192.168.65.254 STREAM host" ;; *) exit "${NO_NAMES:-0}" ;; esac')
  stub('iptables', 'exit 0')
  stub('ip6tables', 'exit 0')
  stub('dockerd-entrypoint.sh', 'exit 0')
  stub('docker', `case "$*" in
  "image inspect"*) grep -F "$5 " "$HAVE" 2>/dev/null | cut -d' ' -f2; exit 0 ;;
  pull*) n=$(cat "$HAVE.n" 2>/dev/null || echo 0); echo $((n + 1)) > "$HAVE.n"; [ "$n" -ge "\${PULL_FAILS:-0}" ] || { echo "connection reset" >&2; exit 1; } ;;
  tag*) echo "$3 \${2#*@}" >> "$HAVE" ;;
  *"--progress plain"*) exit "\${BUILD:-0}" ;;
  *pg_dump*) echo "dump of data"; exit "\${DUMP:-0}" ;;
  "images --digests"*) cat "$HAVE.images" ;;
esac`)
  const zip = (files) => {
    rmSync(at('zip'), { recursive: true })
    for (const [f, t] of Object.entries({ 'docker-compose.yml': 'services:\n', ...files })) {
      mkdirSync(join(at('zip/duckyprobe'), f, '..'), { recursive: true })
      writeFileSync(join(at('zip/duckyprobe'), f), t)
    }
    execFileSync('C:/Windows/System32/tar.exe', ['-a', '-cf', at('src/duckyprobe-src.zip'), '-C', at('zip'), 'duckyprobe'])
    const h = sha(readFileSync(at('src/duckyprobe-src.zip')))
    writeFileSync(at('src/SHA256SUMS'), `${h}  duckyprobe-src.zip\n`)
    return h
  }
  const run = (script, args = [], env = {}) => {
    writeFileSync(at('log'), '')
    const r = spawnSync(bash, [`${unix(dir)}/box/${script}`, ...args], { encoding: 'utf8', env: { ...process.env, PATH: `${at('bin')};C:/Program Files/Git/usr/bin;${process.env.PATH}`, LOG: `${unix(dir)}/log`, HAVE: `${unix(dir)}/have`, SHOP_V4: '172.31.79.10', ...env } })
    return { code: r.status, out: r.stdout, err: r.stderr, log: readFileSync(at('log'), 'utf8') }
  }
  const read = (p) => readFileSync(at(p), 'utf8')
  return { at, run, zip, read, write: (p, t) => writeFileSync(at(p), t), has: (p) => existsSync(at(p)) }
}

const four = readFileSync(join(kit, 'box/images.txt'), 'utf8').trim().split(/\r?\n/)

test('a first installation downloads the four parts and is ready afterwards', () => {
  const b = box()
  const want = b.zip({ 'a.txt': 'one', 'dir/b.txt': 'two' })
  assert.equal(b.run('ready.sh').code, 1)
  const r = b.run('install.sh')
  assert.equal(r.code, 0, r.err)
  assert.equal(r.log.match(/^docker pull ghcr/gm).length, 4)
  assert.match(r.out, /#0 \[downloading part 1 of 4\][^]*#0 \[downloading part 4 of 4\]/)
  assert.doesNotMatch(r.log, /build-only|pg_dump/)
  assert.equal(b.read('app/.installed').trim(), want)
  assert.equal(b.read('app/dir/b.txt'), 'two')
  const env = b.read('app/.env')
  assert.match(env, /^POSTGRES_PASSWORD=[0-9a-f]{64}$/m)
  assert.ok(!r.out.includes(env.match(/POSTGRES_PASSWORD=(.*)/)[1]))
  assert.equal(b.run('ready.sh').code, 0)
  const again = b.run('install.sh')
  assert.equal(again.code, 0)
  assert.doesNotMatch(again.log, /docker/)
})

test('an update saves the data, keeps settings and removes files of the old version', () => {
  const b = box()
  b.zip({ 'old.txt': 'x', 'same.txt': '1' })
  assert.equal(b.run('install.sh').code, 0)
  const env = b.read('app/.env')
  b.write('app/data/mine.txt', 'mine')
  b.write('have', b.read('have').split('\n').filter((l) => !l.startsWith('artex:local')).join('\n'))
  b.zip({ 'new.txt': 'y', 'same.txt': '2' })
  assert.equal(b.run('ready.sh').code, 1)
  const r = b.run('install.sh')
  assert.equal(r.code, 0, r.err)
  assert.equal(r.log.match(/^docker pull/gm).length, 1)
  assert.deepEqual([b.has('app/old.txt'), b.has('app/new.txt'), b.read('app/same.txt'), b.read('app/data/mine.txt')], [false, true, '2', 'mine'])
  assert.equal(b.read('app/.env'), env)
  const dumps = readdirSync(b.at('app/backup'))
  assert.equal(dumps.length, 1)
  assert.match(dumps[0], /^\d{8}-\d{6}\.dump$/)
})

test('an update stops before it changes anything when the data cannot be saved', () => {
  const b = box()
  const first = b.zip({ 'same.txt': '1' })
  b.run('install.sh')
  b.zip({ 'same.txt': '2' })
  const r = b.run('install.sh', [], { DUMP: '1' })
  assert.notEqual(r.code, 0)
  assert.deepEqual([b.read('app/same.txt'), b.read('app/.installed').trim()], ['1', first])
  assert.equal(b.run('install.sh').code, 0)
  assert.equal(b.read('app/same.txt'), '2')
})

test('a short connection problem is tried again', () => {
  const b = box()
  b.zip({})
  const r = b.run('install.sh', [], { PULL_FAILS: '3' })
  assert.equal(r.code, 0, r.err)
  assert.equal(r.out.match(/connection problem, trying again/g).length, 3)
  assert.doesNotMatch(r.log, /build-only/)
})

test('without internet the installation stops instead of building from source, and goes on later', () => {
  const b = box()
  b.zip({})
  const r = b.run('install.sh', [], { PULL_FAILS: '99', NO_NAMES: '2' })
  assert.notEqual(r.code, 0)
  assert.doesNotMatch(r.log, /build-only/)
  assert.match(r.out.trim().split('\n').at(-1), /^#0 \[connection problem/)
  assert.ok(!b.has('app/.installed'))
  rmSync(b.at('have.n'))
  assert.equal(b.run('install.sh').code, 0)
  assert.ok(b.has('app/.installed'))
})

test('when only the ready-made program is out of reach it is built from source', () => {
  const b = box()
  b.zip({})
  const r = b.run('install.sh', [], { PULL_FAILS: '99' })
  assert.equal(r.code, 0, r.err)
  assert.match(r.log, /--profile build-only build/)
  assert.match(r.out, /building it from source: 15-40 minutes/)
  const bad = box()
  bad.zip({})
  assert.notEqual(bad.run('install.sh', [], { PULL_FAILS: '99', BUILD: '1' }).code, 0)
  assert.ok(!bad.has('app/.installed'))
})

test('a damaged source file or list is refused', () => {
  const b = box()
  b.zip({ 'a.txt': '1' })
  b.write('src/duckyprobe-src.zip', 'cut')
  const r = b.run('install.sh')
  assert.notEqual(r.code, 0)
  assert.match(r.out, /does not match SHA256SUMS/)
  assert.ok(!b.has('app/a.txt'))
  b.write('src/SHA256SUMS', '')
  assert.match(b.run('install.sh').out, /does not name the source/)
  assert.equal(b.run('ready.sh').code, 1)
})

test('the AI on this PC gets one open port, and off closes it', () => {
  const b = box()
  b.write('app/.env', 'A=1\nARTEX_LLM_PRIVATE_ENDPOINTS=\nB=2\n')
  let r = b.run('local-ai.sh', ['11434'])
  assert.equal(r.code, 0, r.err)
  assert.equal(b.read('app/.env'), 'A=1\nB=2\nARTEX_LLM_PRIVATE_ENDPOINTS=host.docker.internal:11434\n')
  assert.match(r.log, /iptables -A LOCAL-AI -o eth0 -d 192\.168\.65\.254 -p tcp --dport 11434 -j ACCEPT/)
  assert.match(r.log, /docker compose up -d --no-build/)
  r = b.run('local-ai.sh', ['rule'])
  assert.match(r.log, /--dport 11434/)
  assert.doesNotMatch(r.log, /^docker/m)
  r = b.run('local-ai.sh', ['off'])
  assert.equal(b.read('app/.env'), 'A=1\nB=2\nARTEX_LLM_PRIVATE_ENDPOINTS=\n')
  assert.doesNotMatch(r.log, /--dport/)
})

test('the firewall closes the home network, except the practice shop', () => {
  const b = box()
  b.write('app/.env', 'A=1\nARTEX_LLM_BASE_URL=x\nOPENAI_API_KEY=local\n')
  const r = b.run('engine.sh', [], { INTERNET: 'on' })
  assert.equal(r.code, 0, r.err)
  const rules = r.log.split('\n').filter((l) => l.startsWith('iptables -A DOCKER-USER'))
  const shop = rules.findIndex((l) => l.includes('-d 172.31.79.10 -p tcp --dport 8080 -j RETURN'))
  const drops = ['10.0.0.0/8', '172.16.0.0/12', '192.168.0.0/16', '169.254.0.0/16', '100.64.0.0/10'].map((n) => rules.findIndex((l) => l.includes(`-d ${n} -j DROP`)))
  const all = rules.findIndex((l) => l.endsWith('-o eth0 -j RETURN'))
  assert.ok(shop >= 0 && drops.every((d) => d > shop && d < all), r.log)
  assert.equal(b.read('app/.env'), 'A=1\n')
  assert.match(b.run('engine.sh', [], { INTERNET: 'off' }).log, /-o eth0 -j REJECT[^]*--dns=192\.0\.2\.1/)
})

test('only replaced versions of our own images are removed', () => {
  const b = box()
  const now = four[0].split(' ')[1]
  const old = now.replace(/[0-9a-f]{64}$/, 'a'.repeat(64))
  b.write('have.images', [now, old, 'postgres@sha256:1', 'someone/else@sha256:2'].join('\n') + '\n')
  const r = b.run('tidy.sh')
  assert.equal(r.code, 0)
  assert.deepEqual(r.log.split('\n').filter((l) => l.includes('image rm')), [`docker image rm ${old}`])
})

test('the list names four images by checksum, the scripts have unix line ends in git', () => {
  assert.equal(four.length, 4)
  for (const l of four) assert.match(l, /^artex(-[a-z-]+)?:local ghcr\.io\/bananaspagetti\/duckyprobe(-[a-z-]+)?@sha256:[0-9a-f]{64}$/)
  const ends = execFileSync('git', ['-C', kit, 'ls-files', '--eol', 'box', 'source/SHA256SUMS', 'compose.yml'], { encoding: 'utf8' })
  assert.doesNotMatch(ends, /i\/(crlf|mixed)|w\/(crlf|mixed)/)
  assert.equal(sha(readFileSync(join(kit, 'source/duckyprobe-src.zip'))), readFileSync(join(kit, 'source/SHA256SUMS'), 'utf8').split(' ')[0])
})
