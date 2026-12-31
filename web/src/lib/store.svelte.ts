import { PUBLIC_SERVER_URL } from '$env/static/public';
import { migrateLocalStorage } from './legacy';
import { ui, adopt, setPusher, isDefault, saveState } from './ui.svelte';
import { Api, ApiError, serverBase, wsUrl } from './api';
import type { LinkState } from './connection';
import { startLink, type Link } from './link';
import { cacheGet, cachePut, draftGet, draftSet, kvGet, kvSet, outboxAll, outboxDel, outboxPut, wipe } from './idb';
import type {ChannelFile,  AppState, ChannelInfo, Message, ServerMsg } from './protocol';

/** A message that has been typed but not acknowledged yet. */
export interface Pending {
  client_id: string;
  channel_id: number;
  content: string;
  reply_to: number | null;
  created: number;
  /// Set when the message carries a file. The bytes are already on the server by the time this is queued - the
  /// upload happens first and its token is what the socket carries, so a retry cannot upload twice.
  file?: { token: string; name: string; size: number };
}

migrateLocalStorage();
const KEY = 'session';
const LEGACY = 'koko.session';
const SESSION_CH = 'koko-session';
const SERVER_KEY = 'koko.server';
/** Messages kept in memory per channel. Older ones are dropped from the far end and reload on scroll. */
export const KEEP = 300;

const newId = () => {
  const b = crypto.getRandomValues(new Uint8Array(12));
  return [...b].map((x) => x.toString(16).padStart(2, '0')).join('');
};

class Store {
  base = $state('');
  token = $state<string | null>(null);
  me = $state('');
  link = $state<LinkState>('offline');
  data = $state<AppState | null>(null);
  channelId = $state<number | null>(null);
  messages = $state<Record<number, Message[]>>({});
  pending = $state<Pending[]>([]);
  typing = $state<Record<number, Record<string, number>>>({});
  /** Who the server last said has a live socket. Cleared whenever this tab loses its own connection. */
  present = $state<Record<string, boolean>>({});
  /// The first message that was unread when the channel was opened, or null. Captured once at open and never
  /// recomputed: a line derived on every render from the last id minus the unread count would walk down the channel
  /// as messages arrive while the reader is sitting above it, which is the opposite of what it is for.
  unreadFrom = $state<number | null>(null);
  private capturedFor: number | null = null;

  /** Your own dot follows your own socket, everyone else's follows the server. */
  isOnline(name: string): boolean {
    return name === this.me ? this.link === 'online' : !!this.present[name];
  }
  error = $state('');
  hasMore = $state<Record<number, boolean>>({});
  private api!: Api;
  /** The signed-in REST client, for settings that talk to the server (push). */
  client(): Api {
    return this.api;
  }
  unreadTotal(): number {
    return this.channels().reduce((n, c) => n + c.unread, 0);
  }
  private conn: Link | null = null;
  private sessionBc: BroadcastChannel | null = null;
  private seen = 0;
  /** Channels whose newest page came from the server in this session, not only from the cache. */
  private fetched = new Set<number>();

  async init(): Promise<void> {
    this.base = serverBase(localStorage.getItem(SERVER_KEY), PUBLIC_SERVER_URL ?? '', location.origin);
    // Dev: the vite proxy serves /api and /ws on this origin, so never go cross-origin to the backend.
    if (import.meta.env.DEV && /^https?:\/\/(127\.0\.0\.1|localhost):8080$/.test(this.base)) this.base = location.origin;
    this.api = new Api(this.base);
    if (typeof BroadcastChannel !== 'undefined') {
      this.sessionBc = new BroadcastChannel(SESSION_CH);
      this.sessionBc.onmessage = (ev) => {
        if (ev.data === 'out' && this.token) this.signedOut(false);
        // Another tab signed in: pick the session up from storage.
        else if (ev.data === 'in' && !this.token) void this.restore();
      };
    }
    await this.restore();
  }

  private async restore(): Promise<void> {
    let s = await kvGet<{ token: string; username: string }>(KEY);
    if (!s) {
      // Older builds kept the session in localStorage. Move it, then remove it there.
      const raw = localStorage.getItem(LEGACY);
      if (raw) {
        try {
          const old = JSON.parse(raw) as { token: string; username: string };
          if (typeof old.token === 'string' && typeof old.username === 'string') {
            s = old;
            await kvSet(KEY, s);
          }
        } catch {
          /* ignore */
        }
        localStorage.removeItem(LEGACY);
      }
    }
    if (s && typeof s.token === 'string' && typeof s.username === 'string') await this.start(s.token, s.username);
  }

  setServer(url: string): void {
    const b = serverBase(url, '', '');
    if (!b) throw new Error('Enter an http or https address.');
    localStorage.setItem(SERVER_KEY, b);
    this.base = b;
    this.api = new Api(b);
  }

  async auth(mode: 'login' | 'register', username: string, password: string): Promise<void> {
    this.error = '';
    try {
      const r = await (mode === 'login' ? this.api.login(username, password) : this.api.register(username, password));
      await kvSet(KEY, r);
      this.sessionBc?.postMessage('in');
      await this.start(r.token, r.username);
    } catch (e) {
      this.error = e instanceof ApiError ? e.message : 'Something went wrong. Try again.';
    }
  }

  private async start(token: string, username: string): Promise<void> {
    this.token = token;
    this.me = username;
    this.api.token = token;
    this.pending = (await outboxAll()).sort((a, b) => a.created - b.created);
    // Start from the last known state so the app opens and shows cached messages while offline.
    const cached = await kvGet<AppState>('state');
    if (cached && cached.username === username) {
      this.data = cached;
      this.channelId = (await kvGet<number>('channel')) ?? this.channels()[0]?.id ?? null;
      if (this.channelId !== null) await this.select(this.channelId, true);
    }
    try {
      await this.refresh();
    } catch (e) {
      if (e instanceof ApiError && e.status === 401) return this.signedOut(true);
      this.error = e instanceof ApiError ? e.message : '';
    }
    this.conn = startLink(wsUrl(this.base), token, {
      onFrame: (m) => this.frame(m),
      onState: (s) => {
        this.link = s;
        if (s !== 'online') this.present = {};
        if (s === 'auth') this.signedOut(true);
      },
      lastSeen: () => this.seen
    });
  }

  async signOut(): Promise<void> {
    try {
      await this.api.logout();
    } catch {
      /* the token is dropped locally either way */
    }
    this.signedOut(true);
  }

  private signedOut(announce = true): void {
    this.conn?.stop();
    this.conn = null;
    if (announce) this.sessionBc?.postMessage('out');
    void wipe();
    this.token = null;
    this.data = null;
    this.messages = {};
    this.pending = [];
    this.channelId = null;
    this.seen = 0;
    this.fetched.clear();
    this.link = 'offline';
  }

  /// Pulls the account's appearance (last write wins). If the account has none yet, publishes this device's.
  private async syncAppearance(): Promise<void> {
    try {
      const r = (await this.api.appearanceGet()).appearance;
      if (r) adopt(r);
      else if (!isDefault(ui)) void this.api.appearancePut({ ...ui });
    } catch {
      /* offline: the cached local value stays */
    }
  }

  async refresh(): Promise<void> {
    setPusher((u) => {
      void this.api.appearancePut(u).then(
        () => { saveState.failed = false; },
        () => { saveState.failed = true; },
      );
    });
    void this.syncAppearance();
    const s = await this.api.state();
    this.data = s;
    void kvSet('state', $state.snapshot(s));
    const all = this.channels();
    if (this.channelId === null || !all.some((c) => c.id === this.channelId)) this.channelId = all[0]?.id ?? null;
    if (this.channelId !== null && !this.fetched.has(this.channelId)) {
      if (!this.messages[this.channelId]) await this.select(this.channelId);
      else await this.load(this.channelId);
    }
    if (this.channelId !== null) this.readOpen(this.channelId);
  }

  private readOpen(id: number): void {
    // Before markRead, because opening the channel zeroes the count this is worked out from.
    if (this.capturedFor !== id) {
      this.capturedFor = id;
      const n = this.channels().find((c) => c.id === id)?.unread ?? 0;
      this.unreadFrom = this.firstUnread(id, n);
    }
    const last = this.messages[id]?.at(-1);
    if (last && document.visibilityState === 'visible') this.conn?.send({ t: 'Read', channel_id: id, message_id: last.id });
    this.markRead(id);
  }

  channels(): ChannelInfo[] {
    return this.data ? [...this.data.servers.flatMap((s) => s.channels), ...this.data.dms] : [];
  }

  async select(id: number, cacheOnly = false): Promise<void> {
    if (this.channelId !== id) {
      this.capturedFor = null;
      this.unreadFrom = null;
    }
    this.channelId = id;
    void kvSet('channel', id);
    // The files come from their own route, so opening a channel asks for them whether or not its messages were
    // already here: a channel whose messages arrive over the socket never reaches `load()`.
    void this.loadFiles(id);
    if (!this.messages[id]) {
      const cached = await cacheGet(id);
      if (cached.length) this.messages[id] = cached;
      if (cacheOnly) return;
      await this.load(id);
    }
    this.readOpen(id);
  }

  /// The id of the oldest message that was unread, from a count taken at open. When the count is at or past the page
  /// that was loaded, every message here is unread and the line belongs above the first of them - which is what the
  /// desktop (app.rs:853) and iOS (ChatViewController.swift:264) already do, and what Android's `i > 0` guard was
  /// quietly switching off. Null only when there is nothing to mark.
  private firstUnread(id: number, n: number): number | null {
    const list = this.messages[id];
    if (!list || list.length === 0 || n <= 0) return null;
    return list[Math.max(0, list.length - n)]?.id ?? null;
  }

  private markRead(id: number): void {
    if (!this.data) return;
    for (const c of this.channels()) if (c.id === id) c.unread = 0;
  }

  /// The files on a channel's messages, keyed by the message they belong to, and the signed links the screen needs to
  /// draw them. Links last an hour, so one fetch per file per session is enough; a re-fetch would only be needed by a
  /// tab left open past that, and the image would already be in the browser's cache.
  files: Record<number, ChannelFile> = $state({});
  fileUrls: Record<number, string> = $state({});

  async loadFiles(id: number): Promise<void> {
    try {
      const list = await this.api.channelFiles(id);
      const next: Record<number, ChannelFile> = {};
      for (const f of list) next[f.message_id] = f;
      this.files = { ...this.files, ...next };
    } catch {
      // A channel whose files cannot be listed still shows its messages; a missing picture is not a broken chat.
    }
  }

  /// The link for one file, fetched the first time it is asked for. The screen calls this from an effect, so it has to
  /// be cheap when the answer is already known.
  fileUrl(messageId: number): string | undefined {
    const have = this.fileUrls[messageId];
    if (have) return have;
    void this.api
      .attachmentUrl(messageId)
      .then((r) => {
        // The server answers with a path of its own, not an absolute URL: a web client served from another origin has
        // to put the server's base in front of it or the picture is asked of the wrong host.
        const base = this.base.replace(/\/+$/, '');
        const u = r.url.startsWith('/') ? base + r.url : r.url;
        this.fileUrls = { ...this.fileUrls, [messageId]: u };
      })
      .catch(() => {});
    return undefined;
  }

  /// The signed URL for one file, fetched now if it is not held yet. `fileUrl` starts a fetch and returns undefined,
  /// which is right for drawing - a picture appears when its link arrives - but wrong for a press: a card whose link
  /// never arrived could not be pressed at all, and nothing said why. This one waits, and a press gets an answer.
  async fetchUrl(messageId: number): Promise<string | null> {
    const have = this.fileUrls[messageId];
    if (have) return have;
    try {
      const r = await this.api.attachmentUrl(messageId);
      const base = this.base.replace(/\/+$/, '');
      const u = r.url.startsWith('/') ? base + r.url : r.url;
      this.fileUrls = { ...this.fileUrls, [messageId]: u };
      return u;
    } catch {
      return null;
    }
  }

  async load(id: number, before?: number): Promise<void> {
    try {
      const page = await this.api.history(id, before);
      const cur = this.messages[id] ?? [];
      const merged = before ? [...page, ...cur] : mergeById(cur, page);
      this.messages[id] = merged;
      this.hasMore[id] = page.length >= 50;
      this.fetched.add(id);
      for (const m of page) this.seen = Math.max(this.seen, m.id);
      void cachePut(id, page);
      // Once per channel, not once per page: paging older history should not re-list the files.
      if (!before) void this.loadFiles(id);
    } catch (e) {
      this.error = e instanceof ApiError ? e.message : '';
    }
  }

  loadOlder(id: number): Promise<void> {
    const first = this.messages[id]?.[0];
    return first ? this.load(id, first.id) : Promise.resolve();
  }

  /// A message that carries a file. The upload is the caller's job - it needs the bytes - so this takes the token the
  /// upload returned and queues the message behind it, the same way a plain message is queued.
  sendFile(channel: number, content: string, file: { token: string; name: string; size: number }, replyTo: number | null = null): void {
    const p: Pending = { client_id: newId(), channel_id: channel, content, reply_to: replyTo, created: Date.now(), file: { token: file.token, name: file.name, size: file.size } };
    this.pending.push(p);
    void outboxPut($state.snapshot(p));
    this.flush();
  }

  send(channel: number, content: string, replyTo: number | null = null): void {
    const p: Pending = { client_id: newId(), channel_id: channel, content, reply_to: replyTo, created: Date.now() };
    this.pending.push(p);
    void outboxPut($state.snapshot(p));
    this.flush();
  }

  private flush(): void {
    for (const p of this.pending) {
      if (p.file) {
        this.conn?.send({ t: 'SendFile', channel_id: p.channel_id, client_id: p.client_id, content: p.content, reply_to: p.reply_to, token: p.file.token });
      } else {
        this.conn?.send({ t: 'Send', channel_id: p.channel_id, client_id: p.client_id, content: p.content, reply_to: p.reply_to });
      }
    }
  }

  typingPing = 0;
  sendTyping(channel: number): void {
    const now = Date.now();
    if (now - this.typingPing < 3000) return;
    this.typingPing = now;
    this.conn?.send({ t: 'Typing', channel_id: channel });
  }

  getDraft = (channel: number) => draftGet(channel);
  setDraft = (channel: number, text: string) => draftSet(channel, text);

  edit = (id: number, content: string) => this.conn?.send({ t: 'Edit', id, content });
  remove = (id: number) => this.conn?.send({ t: 'Delete', id });

  private put(m: Message): void {
    this.seen = Math.max(this.seen, m.id);
    void cachePut(m.channel_id, [m]);
    const list = this.messages[m.channel_id];
    if (!list) return; // channel not opened yet: history loads it on first view
    const i = list.findIndex((x) => x.id === m.id);
    if (i >= 0) list[i] = m;
    else {
      list.push(m);
      if (list.length > KEEP + 50) list.splice(0, list.length - KEEP);
    }
  }

  private frame(m: ServerMsg): void {
    switch (m.t) {
      case 'Welcome':
        if (m.gap) {
          this.messages = {};
          this.fetched.clear();
          if (this.channelId !== null) void this.load(this.channelId);
        }
        this.flush();
        void this.refresh();
        break;
      case 'Ack':
      case 'New': {
        const wasFile = this.pending.some((p) => p.client_id === m.message.client_id && p.file);
        for (const p of this.pending) if (p.client_id === m.message.client_id && m.message.author === this.me) void outboxDel(p.client_id);
        this.pending = this.pending.filter((p) => p.client_id !== m.message.client_id || m.message.author !== this.me);
        this.put(m.message);
        // A message that carries a file arrives without it: the file list is a separate route, read when the channel
        // opened, and this message did not exist then. Ask again now that the server has stored it, rather than leave
        // the person looking at their own picture as a message with nothing on it.
        if (wasFile) void this.loadFiles(m.message.channel_id);
        if (m.t === 'New' && m.message.channel_id === this.channelId && document.visibilityState === 'visible') this.conn?.send({ t: 'Read', channel_id: m.message.channel_id, message_id: m.message.id });
        else if (m.t === 'New') for (const c of this.channels()) if (c.id === m.message.channel_id) c.unread++;
        break;
      }
      case 'Edited':
        this.put(m.message);
        break;
      case 'Deleted': {
        const l = this.messages[m.channel_id];
        const x = l?.find((y) => y.id === m.id);
        if (x) {
          x.deleted = true;
          x.content = '';
          void cachePut(m.channel_id, [$state.snapshot(x)]);
        }
        break;
      }
      case 'Rejected':
        void outboxDel(m.client_id);
        this.pending = this.pending.filter((p) => p.client_id !== m.client_id);
        this.error = m.message;
        break;
      case 'Typing': {
        const t = (this.typing[m.channel_id] ??= {});
        t[m.username] = Date.now() + 4000;
        break;
      }
      case 'Presence':
        this.present[m.username] = m.online;
        break;
      case 'ReadUpTo':
        this.markRead(m.channel_id);
        break;
      case 'StateChanged':
        void this.refresh();
        break;
      case 'Error':
        this.error = m.message;
        break;
    }
  }
}

function mergeById(a: Message[], b: Message[]): Message[] {
  const m = new Map<number, Message>();
  for (const x of a) m.set(x.id, x);
  for (const x of b) m.set(x.id, x);
  return [...m.values()].sort((x, y) => x.id - y.id);
}

export const store = new Store();
