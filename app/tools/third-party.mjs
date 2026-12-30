import { execFileSync } from 'node:child_process'
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
const run = execFileSync('cargo', ['metadata', '--format-version', '1', '--filter-platform', 'x86_64-pc-windows-gnu'], { maxBuffer: 1 << 28 })
const packages = JSON.parse(run).packages.filter((p) => p.name !== 'duckyprobe-app').sort((a, b) => a.name.localeCompare(b.name))
const texts = new Map()
const without = []
for (const p of packages) {
  const dir = dirname(p.manifest_path)
  const files = readdirSync(dir).filter((f) => /^(licen[cs]e|copying|copyright|notice)/i.test(f) && !/\.(rs|toml|dir)$/i.test(f))
  const fonts = join(dir, 'fonts')
  if (existsSync(fonts)) files.push(...readdirSync(fonts).filter((f) => /\.txt$/i.test(f)).map((f) => join('fonts', f)))
  let any = false
  for (const f of files) {
    let text
    try { text = readFileSync(join(dir, f), 'utf8').replace(/\r\n/g, '\n').trim() } catch { continue }
    any = true
    texts.set(text, [...(texts.get(text) ?? []), `${p.name} ${p.version}`])
  }
  if (!any) without.push(`${p.name} ${p.version}`)
}
const line = '-'.repeat(78)
const out = ['Parts of other projects inside DuckyProbe.exe', '', 'Each part, its licence and where its source is:', '']
for (const p of packages) out.push(`${p.name} ${p.version}: ${p.license ?? 'see its source'}, https://crates.io/crates/${p.name}/${p.version}`)
out.push('', 'WebView2Loader.dll 1.0.3800.47, https://www.nuget.org/packages/Microsoft.Web.WebView2', '', line, readFileSync('loader/LICENSE.txt', 'utf8').trim(), '')
for (const [text, names] of texts) out.push(line, [...new Set(names)].join(', '), '', text, '')
writeFileSync('THIRD-PARTY.txt', out.join('\n').replace(/\n/g, '\r\n') + '\r\n')
console.log(packages.length, 'parts,', texts.size, 'texts, no text file:', without.join(', '))
