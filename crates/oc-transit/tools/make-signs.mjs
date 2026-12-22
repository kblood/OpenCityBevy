// Writes assets/transit/signs.json: the lettering of the bus stops, the Hangline's stations and the ferry's landings. The places come
// from the crate's own tables, so run it again when those change: node crates/oc-transit/tools/make-signs.mjs
import { readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const source = (name) => readFileSync(join(here, '../src', name), 'utf8')
const round = (v) => Math.round(v * 1000) / 1000
const signs = []
/** `yaw` 0 faces +z. */
const sign = (text, x, y, z, w, h, yaw, ink, back) => signs.push([text.toUpperCase(), ...[x, y, z, w, h, yaw].map(round), ink, back, 0, 1, 0, 24])
const facing = (x, z) => Math.atan2(x, z)

// Buses.
const ways = { SOUTH: [0, 1], NORTH: [0, -1], EAST: [1, 0], WEST: [-1, 0] }
// How far along the road the exported shelter's middle is from the crate's round number.
const SHIFT = { 'Quayside WEST': 0.05, 'Anchor Street WEST': -0.05, 'Customs Street SOUTH': -0.03, 'Harbor Street SOUTH': -0.05, 'Ibis Avenue WEST': -0.45, 'Meridian West WEST': -0.79, 'West Coral Gate WEST': -0.79, 'West Coral Gate EAST': -0.01, 'Meridian West EAST': -0.01 }
const stops = new Map()
let line = 0
for (const row of source('lines.rs').split('mod tests')[0].split('\n')) {
  const number = row.match(/^\s+number: (\d+),/)
  if (number) line = number[1]
  const m = row.match(/^\s+stop\("([^"]+)", \[([^\]]+)\], \[[^\]]+\], (\w+),/)
  if (!m) continue
  const at = m[2].split(',').map(Number)
  const key = at.join()
  if (!stops.has(key)) stops.set(key, { name: m[1], at, way: ways[m[3]], shift: SHIFT[`${m[1]} ${m[3]}`] ?? (m[3] === 'SOUTH' ? -0.45 : -0.35), lines: [] })
  const lines = stops.get(key).lines
  if (!lines.includes(line)) lines.push(line)
}
for (const { name, at: [x, z], way: [dx, dz], shift, lines } of stops.values()) {
  const [lx, lz] = [dz, -dx] // to the road
  sign(name, x + dx * shift + lx * 0.98, 2.68, z + dz * shift + lz * 0.98, 3.2, 0.36, facing(lx, lz), 'f3ead6', '1f4a66')
  // On both faces of the plate that is on the stop's pole.
  const along = shift + 5.4
  for (const side of [-1, 1]) {
    const off = 0.52 + side * 0.06
    sign(`BUS ${lines.join(' ')}`, x + dx * along + lx * off, 2.75, z + dz * along + lz * off, 0.5, 0.6, facing(lx * side, lz * side), '1d2a30', 'e8c14a')
  }
}

// The Hangline.
const [FLOOR, STEPS, TREAD, HALF] = [5.3, 30, 0.3, 7.5]
for (const [, name, foot, up] of source('tram.rs').matchAll(/station\("([^"]+)", (-?[\d.]+), (-?[\d.]+)\)/g)) {
  const [f, u] = [Number(foot), Number(up)]
  sign(name, f - u * 0.64, 3.2, 0, 2.7, 0.44, facing(-u, 0), 'f3ead6', '3f6f78')
  const x = f + u * (STEPS * TREAD + HALF)
  for (const side of [-1, 1]) sign(name, x - u * 3, FLOOR + 2.3, side * 0.05, 2.6, 0.36, facing(0, side), 'f3ead6', '3f6f78')
}

// The ferry.
const DECK = -1.45
for (const [, name, x, z] of source('ferry.rs').matchAll(/Landing \{ name: "([^"]+)", stage: Vec2::new\(([\d.]+), ([\d.]+)\)/g)) {
  for (const side of [-1, 1]) {
    const at = [Number(x) - 1.1 + side * 0.08, Number(z) - 2.5]
    sign(name, at[0], DECK + 2.28, at[1], 1.6, 0.36, facing(side, 0), 'f3ead6', '1f4a66')
    sign('FERRY $4', at[0], DECK + 1.88, at[1], 1.6, 0.3, facing(side, 0), 'e8c14a', '1f4a66')
  }
}

const head = {
  schema: 'opencity-bevy.signs.v1',
  note: 'Written by crates/oc-transit/tools/make-signs.mjs. The sky system draws them with the city\'s own signs.',
  fields: ['text', 'x', 'y', 'z', 'width', 'height', 'yaw', 'colour', 'back', 'neon', 'lit', 'open', 'close'],
}
const text = JSON.stringify(head).slice(0, -1) + ',\n"signs": [\n' + signs.map((s) => JSON.stringify(s)).join(',\n') + '\n]\n}\n'
writeFileSync(join(here, '../../../assets/transit/signs.json'), text)
console.log(`${signs.length} signs, ${stops.size} stops`)
