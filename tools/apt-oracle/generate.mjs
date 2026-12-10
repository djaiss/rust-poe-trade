// Produces the expected results of rust-poe-trade's golden tests by running
// Awakened PoE Trade's own code (constitution, principle V; research R11).
//
//   node tools/apt-oracle/generate.mjs <awakened-poe-trade checkout> <fixtures dir>
//
// For each `<fixtures>/items/<name>.txt` (an item text copied in game), writes
// `<fixtures>/expected/<name>.json` with:
//   parsed     — `parseClipboard` result ({ ok } or { err })
//   presets    — `createPresets` result (filters and stats of every preset, active preset id)
//   tradeMode  — `apiToSatisfySearch` for the active preset ("trade" | "bulk")
//   tradeQuery — the request body for the active preset (`createTradeRequest` of
//                pathofexile-trade.ts, or of pathofexile-bulk.ts with APT's `have` currencies)
//   detailsId  — `getDetailsId`: the poe.ninja entry of the item ({ ns, name, variant } or null)
//
// Nothing is written to the APT checkout: its data files are served through a `fetch`
// replacement and its index files are computed in memory (port of make-index-files.mjs).

import * as esbuild from 'esbuild'
import fnv1a from '@sindresorhus/fnv1a'
import fs from 'node:fs'
import path from 'node:path'
import os from 'node:os'
import { fileURLToPath, pathToFileURL } from 'node:url'

const here = path.dirname(fileURLToPath(import.meta.url))
const [aptArg, fixturesArg] = process.argv.slice(2)
if (!aptArg || !fixturesArg) {
  console.error('usage: node generate.mjs <awakened-poe-trade checkout> <fixtures dir>')
  process.exit(2)
}
const apt = path.resolve(aptArg)
const fixtures = path.resolve(fixturesArg)
const renderer = path.join(apt, 'renderer')
const publicDir = path.join(renderer, 'public')

// Same options as CheckedItem.vue with APT's default settings (contracts/config.md).
const PRESET_OPTIONS = {
  league: 'Standard',
  merchantOnly: true,
  collapseListings: 'api',
  activateStockFilter: false,
  searchStatRange: 10,
  useEn: false,
  currency: null
}

// ---------------------------------------------------------------------------
// Data files: served from the APT checkout, index files built in memory.

function indexFiles (lang) {
  const out = {}
  const toBin = (rows, key) => {
    rows.sort((a, b) => a[key] - b[key])
    const data = new Uint32Array(rows.length * 2)
    rows.forEach((row, i) => { data[i * 2] = row[key]; data[i * 2 + 1] = row.start })
    return data.buffer
  }
  {
    const ndjson = fs.readFileSync(path.join(publicDir, 'data', lang, 'stats.ndjson'), 'utf-8')
    const byRef = []
    const matchers = []
    let start = 0
    while (start !== ndjson.length) {
      const end = ndjson.indexOf('\n', start)
      const statOrGroup = JSON.parse(ndjson.slice(start, end))
      const stats = ('stats' in statOrGroup) ? statOrGroup.stats : [statOrGroup]
      for (const stat of stats) {
        byRef.push({ start, hash: Number(fnv1a(stat.ref, { size: 32 })) })
        for (const m of stat.matchers) {
          matchers.push({ start, hash: Number(fnv1a(m.advanced ?? m.string, { size: 32 })) })
        }
      }
      start = end + 1
    }
    out['stats-ref.index.bin'] = toBin(byRef, 'hash')
    out['stats-matcher.index.bin'] = toBin(matchers, 'hash')
  }
  {
    const ndjson = fs.readFileSync(path.join(publicDir, 'data', lang, 'items.ndjson'), 'utf-8')
    const byKey = new Map()
    let start = 0
    while (start !== ndjson.length) {
      const end = ndjson.indexOf('\n', start)
      const item = JSON.parse(ndjson.slice(start, end))
      const key = `${item.namespace}::${item.refName}`
      if (!byKey.has(key)) {
        byKey.set(key, {
          hashName: Number(fnv1a(`${item.namespace}::${item.name}`, { size: 32 })),
          hashRefName: Number(fnv1a(key, { size: 32 })),
          start
        })
      }
      start = end + 1
    }
    const rows = Array.from(byKey.values())
    out['items-name.index.bin'] = toBin(rows.map(r => ({ ...r })), 'hashName')
    out['items-ref.index.bin'] = toBin(rows.map(r => ({ ...r })), 'hashRefName')
  }
  return out
}

const BASE_URL = pathToFileURL(publicDir).href + '/'
const generatedIndexes = { en: indexFiles('en') }

globalThis.fetch = async (url) => {
  const file = fileURLToPath(String(url))
  const name = path.basename(file)
  const lang = path.basename(path.dirname(file))
  const body = generatedIndexes[lang]?.[name] ?? fs.readFileSync(file)
  return new Response(body)
}

// ---------------------------------------------------------------------------
// Bundle APT's code.

const stub = (file) => path.join(here, 'stubs', file)
const STUBS = [
  [/[/\\]web[/\\]background[/\\]IPC(\.ts)?$/, stub('IPC.ts')],
  [/[/\\]web[/\\]background[/\\]Leagues(\.ts)?$/, stub('Leagues.ts')],
  [/[/\\]web[/\\]Config(\.ts)?$/, stub('Config.ts')]
]

const aptPlugin = {
  name: 'apt',
  setup (build) {
    build.onResolve({ filter: /^@(ipc)?\// }, async (args) => {
      const rest = args.path.replace(/^@ipc\//, '').replace(/^@\//, '')
      const base = args.path.startsWith('@ipc/') ? path.join(apt, 'ipc') : path.join(renderer, 'src')
      const resolved = await build.resolve('./' + rest, { resolveDir: base, kind: args.kind })
      return { path: resolved.path }
    })
    build.onResolve({ filter: /.*/ }, async (args) => {
      if (args.pluginData === 'stubbed' || !args.path.startsWith('.')) return undefined
      const full = path.resolve(args.resolveDir, args.path)
      for (const [re, target] of STUBS) {
        if (re.test(full)) return { path: target }
      }
      return undefined
    })
    build.onLoad({ filter: /\.ts$/ }, async (args) => {
      for (const [re, target] of STUBS) {
        if (re.test(args.path) && args.path !== target) {
          return { contents: fs.readFileSync(target, 'utf-8'), loader: 'ts' }
        }
      }
      return undefined
    })
  }
}

const outfile = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'apt-oracle-')), 'bundle.mjs')
await esbuild.build({
  entryPoints: [path.join(here, 'entry.ts')],
  bundle: true,
  format: 'esm',
  platform: 'node',
  outfile,
  logLevel: 'error',
  // CommonJS dependencies (object-hash) require Node built-ins
  banner: { js: "import { createRequire } from 'node:module'; const require = createRequire(import.meta.url);" },
  nodePaths: [path.join(here, 'node_modules')],
  plugins: [aptPlugin],
  define: { 'import.meta.env.BASE_URL': JSON.stringify(BASE_URL) }
})
const aptCode = await import(pathToFileURL(outfile).href)
fs.rmSync(path.dirname(outfile), { recursive: true, force: true })
await aptCode.init('en')

// ---------------------------------------------------------------------------
// Run every fixture.

// JSON with Maps/Sets made readable and `undefined` fields dropped.
function plain (value) {
  return JSON.parse(JSON.stringify(value, (_key, v) => {
    if (v instanceof Map) return Object.fromEntries(v)
    if (v instanceof Set) return Array.from(v)
    return v
  }))
}

function bulkHave (item) {
  // TradeBulk.vue: override for Chaos and Divine Orbs
  if (item.info.refName === 'Chaos Orb') return ['divine']
  if (item.info.refName === 'Divine Orb') return ['chaos']
  return ['divine', 'chaos']
}

function expectedFor (text) {
  const parsed = aptCode.parseClipboard(text)
  if (parsed.isErr()) return { parsed: { err: parsed.error } }
  const item = parsed.value
  const presets = aptCode.createPresets(item, PRESET_OPTIONS)
  const active = presets.presets.find(p => p.id === presets.active)
  const tradeMode = aptCode.apiToSatisfySearch(item, active.stats, active.filters)
  const tradeQuery = (tradeMode === 'bulk')
    ? aptCode.createBulkRequest(active.filters, item, bulkHave(item))
    : aptCode.createTradeRequest(active.filters, active.stats)
  const detailsId = aptCode.getDetailsId(item) ?? null
  return plain({ parsed: { ok: item }, presets, tradeMode, tradeQuery, detailsId })
}

const itemsDir = path.join(fixtures, 'items')
const expectedDir = path.join(fixtures, 'expected')
fs.mkdirSync(expectedDir, { recursive: true })
const files = fs.existsSync(itemsDir)
  ? fs.readdirSync(itemsDir).filter(f => f.endsWith('.txt')).sort()
  : []
let failures = 0
for (const file of files) {
  const name = path.basename(file, '.txt')
  try {
    // the game copies with CRLF line endings; APT parses the clipboard as is
    const text = fs.readFileSync(path.join(itemsDir, file), 'utf-8')
    const expected = expectedFor(text)
    fs.writeFileSync(path.join(expectedDir, `${name}.json`), JSON.stringify(expected, null, 2) + '\n')
  } catch (e) {
    failures += 1
    console.error(`${file}: ${e.stack ?? e}`)
  }
}
console.log(`${files.length - failures}/${files.length} fixtures written to ${expectedDir}`)
process.exit(failures ? 1 : 0)
