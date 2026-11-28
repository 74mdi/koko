<script lang="ts">
  import { store } from './store.svelte';
  import { normalizeUsername, passwordOk, usernameMessage, PASSWORD_MIN } from './rules';
  let mode = $state<'login' | 'register'>('login');
  let username = $state('');
  let password = $state('');
  let busy = $state(false);
  let local = $state('');
  async function submit(e: SubmitEvent) {
    e.preventDefault();
    local = '';
    const n = normalizeUsername(username);
    if (!n.ok) return void (local = usernameMessage[n.error]);
    if (mode === 'register' && !passwordOk(password)) return void (local = `Use at least ${PASSWORD_MIN} characters.`);
    busy = true;
    await store.auth(mode, n.name, password);
    busy = false;
  }
</script>

<main class="login">
  <form onsubmit={submit} aria-labelledby="t">
    <p class="brand">Koko</p>
    <p class="mean">from "coucou", a friendly French hello</p>
    <h1 id="t">{mode === 'login' ? 'Sign in' : 'Create account'}</h1>
    <label>Username<input name="username" autocomplete="username" autocapitalize="none" spellcheck="false" bind:value={username} required /></label>
    <label>Password<input name="password" type="password" autocomplete={mode === 'login' ? 'current-password' : 'new-password'} bind:value={password} required /></label>
    <p class="err" role="alert">{local || store.error}</p>
    <button class="btn primary" disabled={busy}>{mode === 'login' ? 'Sign in' : 'Create account'}</button>
    <button type="button" class="switch" onclick={() => { mode = mode === 'login' ? 'register' : 'login'; local = ''; store.error = ''; }}>
      {mode === 'login' ? 'New here?' : 'Have an account?'} <span>{mode === 'login' ? 'Create an account' : 'Sign in'}</span>
    </button>
    <p class="fine">Server: {store.base}. No end-to-end encryption in version 1.</p>
  </form>
</main>
