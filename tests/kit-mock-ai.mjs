import http from 'node:http'
http.createServer((q, r) => {
  let b = ''
  q.on('data', d => b += d).on('end', () => {
    const j = b ? JSON.parse(b) : {}
    const a = q.headers.authorization || q.headers['x-api-key'] || ''
    const send = (c, o) => { r.writeHead(c, { 'content-type': 'application/json' }); r.end(JSON.stringify(o)) }
    if (q.url.endsWith('/models')) return send(200, { data: [{ id: 'small-a' }, { id: 'small-b' }] })
    if (a.includes('BAD')) return send(401, { error: { message: 'bad key' } })
    if (j.model === 'busy') return send(503, { error: { message: 'model overloaded' } })
    if (j.model === 'cut') return q.socket.destroy()
    if (j.model === 'poor') return send(402, { error: { message: 'pay' } })
    if (j.model === 'limit') return send(429, { error: { message: 'slow down' } })
    if (j.model === 'echo') return send(500, { error: { message: `no ${a.replace('Bearer ', '')}` } })
    if (j.model === 'nope') return send(404, { error: { message: 'model nope not found' } })
    send(200, { choices: [] })
  })
}).listen(0, '127.0.0.1', function () { console.log(this.address().port) })
