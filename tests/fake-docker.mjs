import { appendFileSync, existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
const dir = process.env.FAKE_DOCKER
const args = process.argv.slice(2).join(' ')
const log = join(dir, 'docker.log')
const past = existsSync(log) ? readFileSync(log, 'utf8') : ''
const rules = JSON.parse(readFileSync(join(dir, 'docker.json'), 'utf8'))
const i = rules.findIndex(([what, , , , times = Infinity], n) => args.includes(what) && past.split('\n').filter((l) => l.startsWith(`${n}\t`)).length < times)
appendFileSync(log, `${i}\t${args}\n`)
const [, code = 0, out = '', err = ''] = rules[i] ?? []
process.stdout.write(out)
process.stderr.write(err)
process.exitCode = code
