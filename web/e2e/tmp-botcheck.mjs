// Is the webhook's bot account in the state's member list? Run against a fresh local server.
const SERVER = 'http://127.0.0.1:18090';
const post = async (path, body, token) => {
  const r = await fetch(SERVER + path, { method: 'POST', headers: { 'content-type': 'application/json', ...(token ? { authorization: 'Bearer ' + token } : {}) }, body: JSON.stringify(body) });
  return { status: r.status, json: r.ok ? await r.json() : null };
};
const get = async (path, token) => (await fetch(SERVER + path, { headers: { authorization: 'Bearer ' + token } })).json();
const tag = Math.random().toString(36).slice(2, 8);
const ta = (await post('/api/register', { username: 'alice' + tag, password: 'password123' })).json.token;
const sid = (await post('/api/servers', { name: 'home' }, ta)).json.server_id;
const cid = (await get('/api/state', ta)).servers.find((s) => s.id === sid).channels[0].id;
console.log('members before', JSON.stringify((await get('/api/state', ta)).servers[0].members));
await post(`/api/channels/${cid}/webhooks`, { name: 'bot' + tag }, ta);
const st = await get('/api/state', ta);
console.log('members after ', JSON.stringify(st.servers[0].members));
const mi = await fetch(SERVER + `/api/servers/${sid}/members/bot${tag}`, { headers: { authorization: 'Bearer ' + ta } });
console.log('member_info for the bot:', mi.status);
