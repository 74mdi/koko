// Seed one account with one picture message, through the server's own HTTP surface and one socket frame.
// Prints the login the desktop client needs. Nothing writes the database directly.
import { readFileSync } from 'node:fs';

// Node 22 and later have a global WebSocket; 20 does not, and the first Windows run died here with a bare
// `ReferenceError: WebSocket is not defined` that said nothing about the version. Say it instead.
if (typeof WebSocket === 'undefined') {
  console.error('picseed: this needs Node 22 or newer for a global WebSocket (running ' + process.version + ')');
  process.exit(2);
}

const SERVER = process.argv[2] ?? 'http://127.0.0.1:8173';
const FIXTURE = process.argv[3] ?? process.env.FIXTURE ?? '/home/sandbox/koko/web/e2e/koko-big.png';
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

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
  if (!r.ok) throw new Error(`${path} ${r.status} ${t}`);
  return t ? JSON.parse(t) : {};
};

const { token } = await post('/api/register', { username: 'alice', password: 'password123' });
const { server_id } = await post('/api/servers', { name: 'desk' }, token);
const st = await (await fetch(SERVER + '/api/state', { headers: { authorization: `Bearer ${token}` } })).json();
const channel = st.servers.find((s) => s.id === server_id).channels[0];
const up = await post(`/api/channels/${channel.id}/files`, readFileSync(FIXTURE), token, true, {
  'content-type': 'image/png', 'x-koko-name': 'koko-big.png',
});

const ws = new WebSocket(SERVER.replace('http', 'ws') + '/ws');
ws.binaryType = 'arraybuffer';
const frames = [];
await new Promise((res, rej) => {
  ws.onerror = rej;
  ws.onopen = () => {
    ws.send(mp({ Hello: [token, 0] }));
    setTimeout(() => {
      ws.send(mp({ Caps: { files: true } }));
      ws.send(mp({ SendFile: [channel.id, 'seed-pic', 'koko-big.png', null, up.token] }));
      setTimeout(res, 900);
    }, 600);
  };
  ws.onmessage = (e) => frames.push(Buffer.from(new Uint8Array(e.data)).toString('latin1').slice(0, 80));
});
ws.close();
const acked = frames.some((f) => f.includes('Ack'));
if (!acked) throw new Error('no Ack: ' + JSON.stringify(frames));
await wait(200);
console.log(JSON.stringify({ username: 'alice', password: 'password123', channel: channel.id, sha256: up.sha256, size: up.size, acked }));
