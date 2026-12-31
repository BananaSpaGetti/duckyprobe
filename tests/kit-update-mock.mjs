import { createServer } from 'node:http'
import { existsSync, readFileSync } from 'node:fs'
const [, , dir] = process.argv
let hits = 0
createServer((q, r) => {
  if (q.url === '/hits') return r.end(String(hits))
  if (q.url === '/reset') { hits = 0; return r.end('ok') }
  hits++
  const f = dir + q.url.split('?')[0]
  if (!existsSync(f)) { r.statusCode = 404; return r.end() }
  r.setHeader('content-type', f.endsWith('.json') ? 'application/json; charset=utf-8' : 'application/octet-stream')
  r.end(readFileSync(f))
}).listen(0, '127.0.0.1', function () { console.log(this.address().port) })
