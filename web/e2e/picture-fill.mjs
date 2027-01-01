// The picture rule on the web client, measured on the real app: fill the message column, cap the height at 240, crop at
// the centre. Run against a live server and a built site:
//
//   node e2e/picture-fill.mjs                       # server :18090, site :4173
//   node e2e/picture-fill.mjs http://127.0.0.1:8710 http://127.0.0.1:9710 /downloads/frame.png
//
// KOKO_PICTURE_SELFTEST=1 makes it assert the old behaviour instead, so a run of that is EXPECTED to fail: it is how the
// assertion is shown to be able to fail. A green selftest would mean the check measures nothing.
import { chromium } from 'playwright-core';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const SERVER = process.argv[2] ?? 'http://127.0.0.1:18090';
const SITE = process.argv[3] ?? 'http://127.0.0.1:4173';
const SHOT = process.argv[4] ?? null;
const SELFTEST = process.env.KOKO_PICTURE_SELFTEST === '1';
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

// Just enough msgpack for the one client frame this needs: strings, small ints, null, arrays, one-key maps. The web
// client encodes the same shapes in src/lib/protocol.ts.
function mp(v) {
  if (v === null) return Buffer.from([0xc0]);
  if (typeof v === 'number') {
    if (v >= 0 && v < 128) return Buffer.from([v]);
    const b = Buffer.alloc(5); b[0] = 0xce; b.writeUInt32BE(v, 1); return b;
  }
  if (typeof v === 'string') {
    const b = Buffer.from(v);
    return b.length < 32 ? Buffer.concat([Buffer.from([0xa0 | b.length]), b]) : Buffer.concat([Buffer.from([0xd9, b.length]), b]);
  }
  if (Array.isArray(v)) return Buffer.concat([Buffer.from([0x90 | v.length]), ...v.map(mp)]);
  const keys = Object.keys(v);
  return Buffer.concat([Buffer.from([0x80 | keys.length]), ...keys.flatMap((k) => [mp(k), mp(v[k])])]);
}

const post = async (path, body, token, raw, headers = {}) => {
  const h = { ...headers };
  if (token) h.authorization = `Bearer ${token}`;
  if (!raw) h['content-type'] = 'application/json';
  const r = await fetch(SERVER + path, { method: 'POST', headers: h, body: raw ? body : JSON.stringify(body) });
  const t = await r.text();
  assert.ok(r.ok, `${path} ${r.status} ${t}`);
  return t ? JSON.parse(t) : {};
};

const tag = Math.random().toString(36).slice(2, 8);
const { token } = await post('/api/register', { username: 'pic' + tag, password: 'password123' });
const { server_id } = await post('/api/servers', { name: 'proof' }, token);
const st = await (await fetch(SERVER + '/api/state', { headers: { authorization: `Bearer ${token}` } })).json();
const channel = st.servers.find((s) => s.id === server_id).channels[0];

// The fixture is a committed 400x1200 portrait (e2e/koko-big.png), the shape that tells the two behaviours apart: fitted
// inside the cap it draws about 80px wide, filling the column it draws the column's width.
const up = await post(`/api/channels/${channel.id}/files`, readFileSync(new URL('./koko-big.png', import.meta.url)), token, true, {
  'content-type': 'image/png', 'x-koko-name': 'koko-big.png',
});

// One WebSocket frame, the shape the web client sends for a file.
const ws = new WebSocket(SERVER.replace('http', 'ws') + '/ws');
ws.binaryType = 'arraybuffer';
const frames = [];
await new Promise((res, rej) => {
  ws.onerror = rej;
  ws.onopen = () => {
    ws.send(mp({ Hello: [token, 0] }));
    setTimeout(() => {
      ws.send(mp({ Caps: { files: true } }));
      ws.send(mp({ SendFile: [channel.id, 'seed-' + tag, 'koko-big.png', null, up.token] }));
      setTimeout(res, 1000);
    }, 700);
  };
  ws.onmessage = (e) => frames.push(Buffer.from(new Uint8Array(e.data)).toString('latin1').slice(0, 80));
});
ws.close();
assert.ok(frames.some((f) => f.includes('Ack')), 'the server never acknowledged the message: ' + JSON.stringify(frames));

const browser = await chromium.launch({ executablePath: '/usr/bin/google-chrome', args: ['--no-sandbox'] });
const ctx = await browser.newContext({ viewport: { width: 1100, height: 900 } });
await ctx.addInitScript((s) => localStorage.setItem('koko.server', s), SERVER);
const page = await ctx.newPage();
await page.goto(`${SITE}/app/`, { waitUntil: 'load' });
await wait(1800);
await page.locator('input').nth(0).fill('pic' + tag);
await page.locator('input[type=password]').first().fill('password123');
await page.keyboard.press('Enter');
await page.waitForSelector('.msg .file img', { timeout: 15_000 });

const m = await page.evaluate(() => {
  const img = document.querySelector('.msg .file img');
  const box = img.getBoundingClientRect();
  const col = img.parentElement.parentElement.getBoundingClientRect(); // .text: the message body column
  const cs = getComputedStyle(img);
  return {
    natural: [img.naturalWidth, img.naturalHeight],
    img: { w: +box.width.toFixed(1), h: +box.height.toFixed(1) },
    column: { w: +col.width.toFixed(1) },
    objectFit: cs.objectFit, objectPosition: cs.objectPosition, maxHeight: cs.maxHeight,
    // What sits to the left of the body column: the grid's time and name columns, and who is in them.
    gutter: (() => {
      const li = img.closest('.msg');
      const r = (el) => (el ? +el.getBoundingClientRect().left.toFixed(1) : null);
      return {
        grid: getComputedStyle(li).gridTemplateColumns,
        time: r(li.querySelector('.time')), who: r(li.querySelector('.who')), text: r(li.querySelector('.text')),
        whoText: li.querySelector('.who')?.textContent?.trim() ?? null,
        avatars: li.querySelectorAll('img,svg,[class*=avatar]').length,
      };
    })(),
  };
});
const seen = `column=${m.column.w}px picture=${m.img.w}x${m.img.h}px fit=${m.objectFit} at=${m.objectPosition} cap=${m.maxHeight} natural=${m.natural.join('x')}`;
console.log('measured:', seen);
console.log('gutter:', JSON.stringify(m.gutter));
if (SHOT) { await page.screenshot({ path: SHOT }); console.log('frame:', SHOT); }
await browser.close();

if (SELFTEST) {
  // The old behaviour: fitted inside the cap, 260 tall, squashed. If this run passes, the check cannot tell them apart.
  assert.ok(m.img.w < 100, 'SELFTEST: expected the old fitted behaviour, measured ' + seen);
  assert.ok(m.img.h > 250, 'SELFTEST: expected the old 260 cap, measured ' + seen);
  console.log('SELFTEST FAILED AS IT SHOULD: the assertion can tell the two behaviours apart');
  process.exit(1);
}

assert.deepEqual(m.natural, [400, 1200], 'the fixture is not the 400x1200 portrait: ' + seen);
assert.ok(Math.abs(m.img.w - m.column.w) <= 1, 'the picture does not fill the column: ' + seen);
assert.ok(Math.abs(m.img.h - 240) <= 1, 'the picture is not capped at 240: ' + seen);
assert.equal(m.objectFit, 'cover', 'the picture is not cropped: ' + seen);
assert.equal(m.objectPosition, '50% 50%', 'the crop is not anchored at the centre: ' + seen);
console.log('picture rule holds:', seen);
