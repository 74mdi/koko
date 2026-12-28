// End-to-end check for server settings on the web client: invite revoke and webhook delete.
// Run: node e2e/settings.mjs (koko-server on :18090, built site on :4173).
import { chromium } from 'playwright-core';
import assert from 'node:assert/strict';

const SERVER = 'http://127.0.0.1:18090';
const SITE = 'http://127.0.0.1:4173';
const post = async (path, body, token) => {
  const r = await fetch(SERVER + path, {
    method: 'POST',
    headers: { 'content-type': 'application/json', ...(token ? { authorization: 'Bearer ' + token } : {}) },
    body: JSON.stringify(body),
  });
  return { status: r.status, json: r.ok ? await r.json() : null };
};
const get = async (path, token) => {
  const r = await fetch(SERVER + path, { headers: { authorization: 'Bearer ' + token } });
  return r.ok ? r.json() : null;
};

const tag = Math.random().toString(36).slice(2, 8);
const alice = 'alice' + tag;
const bob = 'bob' + tag;
const ta = (await post('/api/register', { username: alice, password: 'password123' })).json.token;
const tb = (await post('/api/register', { username: bob, password: 'password123' })).json.token;
const sid = (await post('/api/servers', { name: 'home' }, ta)).json.server_id;
const state = await get('/api/state', ta);
const cid = state.servers.find((s) => s.id === sid).channels[0].id;
const hookName = 'bot' + tag;
const made = await post(`/api/channels/${cid}/webhooks`, { name: hookName }, ta);
assert.equal(made.status, 200, 'a hook can be made');

const browser = await chromium.launch({ executablePath: '/usr/bin/google-chrome', args: ['--no-sandbox'] });
const ctx = await browser.newContext({ viewport: { width: 1200, height: 900 } });
await ctx.addInitScript((s) => localStorage.setItem('koko.server', s), SERVER);
const page = await ctx.newPage();
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));

await page.goto(SITE + '/app/');
await page.fill('input[name=username]', alice);
await page.fill('input[name=password]', 'password123');
await page.click('button.btn:has-text("Sign in")');
await page.waitForSelector('.shell');
await page.click('button.chan:has-text("Server settings")');
await page.waitForSelector('dialog.settings');

// The hook made over the API is listed, and the trash next to it removes it.
// Scoped to the webhooks row ("#channel · name"): the member list also shows the bot's name.
const hookRow = `dialog.settings .srow:has-text("· ${hookName}")`;
await page.waitForSelector(hookRow, { timeout: 15000 });
assert.equal((await get(`/api/channels/${cid}/webhooks`, ta)).length, 1, 'one hook before the click');
await page.click(`button[aria-label="Delete webhook ${hookName}"]`);
await page.waitForSelector(hookRow, { state: 'detached', timeout: 15000 });
assert.equal((await get(`/api/channels/${cid}/webhooks`, ta)).length, 0, 'the hook is gone from the server');

// An invite made in the sheet can be revoked, and the server refuses the code afterwards.
await page.click('button:has-text("New invite link")');
const codeEl = await page.waitForSelector('dialog.settings code');
const code = (await codeEl.innerText()).trim();
assert.match(code, /^[0-9a-f]{12}$/, 'the sheet shows a code');
await page.click('button:text-is("Revoke")');
await page.waitForSelector('dialog.settings code', { state: 'detached', timeout: 15000 });
const used = await post('/api/join', { code }, tb);
assert.equal(used.status, 404, 'a revoked code cannot join');

// Revoking every code kills one made elsewhere, which is the case the single revoke cannot reach.
const elsewhere = (await post(`/api/servers/${sid}/invites`, {}, ta)).json.code;
await page.click('button:has-text("Revoke every invite code")');
await page.click('button:text-is("Revoke every code")');
await page.waitForTimeout(500);
const used2 = await post('/api/join', { code: elsewhere }, tb);
assert.equal(used2.status, 404, 'revoke every code kills a code made elsewhere');

assert.deepEqual(errors, [], 'no page errors');
await browser.close();
console.log('settings e2e ok');
