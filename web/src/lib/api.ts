import type { AppState, ChannelFile, Message, ServerIcon } from './protocol';

export class ApiError extends Error {
  constructor(public status: number, message: string) {
    super(message);
  }
}

/** Where the chat server lives: runtime override first, then the build-time default, then this origin. */
export function serverBase(override: string | null, buildTime: string, origin: string): string {
  for (const c of [override, buildTime]) {
    if (!c) continue;
    try {
      const u = new URL(c);
      if (u.protocol === 'https:' || u.protocol === 'http:') return u.origin;
    } catch {
      /* fall through */
    }
  }
  return origin;
}

export const wsUrl = (base: string) => base.replace(/^http/, 'ws') + '/ws';

export interface MemberInfo {
  username: string;
  role: 'owner' | 'admin' | 'member';
  /** ms epoch. For memberships older than the server upgrade this is the account creation time. */
  joined: number;
  account_created: number;
  messages: number;
  online: boolean;
}

export class Api {
  constructor(public base: string, public token: string | null = null) {}

  private async call<T>(method: string, path: string, body?: unknown): Promise<T> {
    const headers: Record<string, string> = {};
    if (body !== undefined) headers['content-type'] = 'application/json';
    if (this.token) headers.authorization = 'Bearer ' + this.token;
    let res: Response;
    try {
      res = await fetch(this.base + path, { method, headers, body: body === undefined ? undefined : JSON.stringify(body) });
    } catch {
      throw new ApiError(0, "Can't reach the server.");
    }
    const text = await res.text();
    let json: unknown = null;
    try {
      json = text ? JSON.parse(text) : null;
    } catch {
      /* not JSON */
    }
    if (!res.ok) {
      const msg = json && typeof json === 'object' && 'error' in json && typeof (json as { error: unknown }).error === 'string' ? (json as { error: string }).error : 'Request failed.';
      throw new ApiError(res.status, msg);
    }
    return json as T;
  }

  register = (username: string, password: string) => this.call<{ token: string; username: string }>('POST', '/api/register', { username, password });
  login = (username: string, password: string) => this.call<{ token: string; username: string }>('POST', '/api/login', { username, password });
  logout = () => this.call<unknown>('POST', '/api/logout');
  state = () => this.call<AppState>('GET', '/api/state');
  history = (channel: number, before?: number, limit = 50) =>
    this.call<Message[]>('GET', `/api/channels/${channel}/messages?limit=${limit}${before ? '&before=' + before : ''}`);
  /// The files on a channel's messages. One request per channel, not per message: a channel with fifty pictures would
  /// otherwise be fifty round trips before anything could be drawn.
  channelFiles = (channel: number) => this.call<ChannelFile[]>('GET', `/api/channels/${channel}/files`);
  /// A signed link for one file, good for an hour. The bytes never travel on this call.
  attachmentUrl = (messageId: number) => this.call<{ url: string; expires_in: number }>('GET', `/api/attachments/${messageId}/url`);
  /// Sends a file's bytes to a channel and gets back the token that attaches them to a message. The route takes the
  /// raw body with the name and the type in headers, so this is a plain fetch rather than the JSON helper - a file
  /// put through JSON would be base64 and a third larger, and the server streams this straight to disk.
  upload = async (channel: number, file: File): Promise<{ token: string; sha256: string; size: number }> => {
    const r = await fetch(`${this.base}/api/channels/${channel}/files`, {
      method: 'POST',
      headers: { authorization: `Bearer ${this.token}`, 'content-type': file.type || 'application/octet-stream', 'x-koko-name': file.name },
      body: file,
    });
    const body = await r.json().catch(() => null);
    if (!r.ok) throw new Error((body as { error?: string } | null)?.error ?? `upload failed (${r.status})`);
    return body as { token: string; sha256: string; size: number };
  };
  createServer = (name: string) => this.call<{ server_id: number }>('POST', '/api/servers', { name });
  createChannel = (server: number, name: string) => this.call<{ channel_id: number }>('POST', `/api/servers/${server}/channels`, { name });
  invite = (server: number) => this.call<{ code: string }>('POST', `/api/servers/${server}/invites`);
  /** Takes one invite code back. */
  revokeInvite = (server: number, code: string) => this.call<{ deleted: number }>('POST', `/api/servers/${server}/invites/delete`, { code });
  /** Takes every code on the server back. The only way to kill a link that is no longer on screen. */
  revokeAllInvites = (server: number) => this.call<{ deleted: number }>('POST', `/api/servers/${server}/invites/delete`, {});
  /** A channel's hooks. No secret comes back: the URL is shown once when the hook is made. */
  webhooks = (channel: number) => this.call<{ id: number; name: string; created: number }[]>('GET', `/api/channels/${channel}/webhooks`);
  deleteWebhook = (id: number) => this.call<unknown>('POST', `/api/webhooks/${id}/delete`);
  join = (code: string) => this.call<{ server_id: number }>('POST', '/api/join', { code });
  appearanceGet = () => this.call<{ appearance: { theme: string; shape: string; accent: string } | null }>('GET', '/api/appearance');
  appearancePut = (a: { theme: string; shape: string; accent: string }) => this.call<unknown>('PUT', '/api/appearance', a);
  pushKey = () => this.call<{ key: string }>('GET', '/api/push/key');
  pushAdd = (b: { kind: string; endpoint: string; p256dh?: string; auth?: string }) => this.call<unknown>('POST', '/api/push', b);
  pushRemove = (endpoint: string) => this.call<unknown>('POST', '/api/push/remove', { endpoint });
  memberInfo = (server: number, name: string) =>
    this.call<MemberInfo>('GET', `/api/servers/${server}/members/${encodeURIComponent(name)}`);
  openDm = (username: string) => this.call<{ channel_id: number }>('POST', '/api/dms', { username });
  createCategory = (server: number, name: string) => this.call<{ category_id: number }>('POST', `/api/servers/${server}/categories`, { name });
  renameCategory = (id: number, name: string) => this.call<unknown>('POST', `/api/categories/${id}/rename`, { name });
  deleteCategory = (id: number) => this.call<unknown>('POST', `/api/categories/${id}/delete`);
  setChannelCategory = (channel: number, category: number | null) => this.call<unknown>('POST', `/api/channels/${channel}/category`, { category });
  searchUsers = (q: string) => this.call<string[]>('GET', `/api/users?q=${encodeURIComponent(q)}`);
  serverSettings = (server: number, b: { name?: string; icon?: ServerIcon | null }) => this.call<unknown>('POST', `/api/servers/${server}/settings`, b);
  renameChannel = (id: number, name: string) => this.call<unknown>('POST', `/api/channels/${id}/rename`, { name });
  deleteChannel = (id: number) => this.call<unknown>('POST', `/api/channels/${id}/delete`);
  leaveServer = (server: number) => this.call<unknown>('POST', `/api/servers/${server}/leave`);
  deleteServer = (server: number, name: string) => this.call<unknown>('POST', `/api/servers/${server}/delete`, { name });
  kick = (server: number, name: string) => this.call<unknown>('DELETE', `/api/servers/${server}/members/${encodeURIComponent(name)}`);
}
