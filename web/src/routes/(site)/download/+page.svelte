<script lang="ts">
  import { onMount, tick } from 'svelte';
  import releases from '$lib/releases.json';
  import { repoUrl } from '$lib/links';
  import { latest, type Asset } from '$lib/releases';
  // The list built into the site is the starting point. The page then asks GitHub for the newest release, so a new tag shows up without a redeploy.
  let assets = $state(releases.assets as Asset[]);
  let tag = $state(releases.tag as string | null);
  let failed = $state(false);
  const repo = releases.repo ?? repoUrl.replace(/^https:\/\/github\.com\//, '');
  const labels: Record<string, string> = { exe: 'Windows installer', deb: 'Debian, Ubuntu (.deb)', rpm: 'Fedora (.rpm)', appimage: 'AppImage', flatpak: 'Flatpak', arch: 'Arch (PKGBUILD)', apk: 'Android (APK)', ipa: 'iPhone (.ipa, unsigned)' };
  const os: Record<string, string> = { exe: 'windows', apk: 'android', ipa: 'ios' };
  const order = Object.keys(labels);
  const sorted = $derived([...assets].sort((a, b) => order.indexOf(a.kind) - order.indexOf(b.kind) || a.name.localeCompare(b.name)));
  const size = (n: number) => (n < 1048576 ? Math.max(1, Math.round(n / 1024)) + ' KB' : (n / 1048576).toFixed(1) + ' MB');
  const label = (a: Asset) => (a.kind === 'arch' ? (a.name.endsWith('-bin') ? 'Arch (PKGBUILD, prebuilt)' : 'Arch (PKGBUILD, from source)') : labels[a.kind]);
  onMount(async () => {
    if (!repo) return;
    try {
      const rel = await latest(repo);
      if (rel) {
        assets = rel.assets;
        tag = rel.tag;
      }
      failed = false;
    } catch {
      failed = assets.length === 0;
    }
    await tick();
    const s = document.createElement('script');
    s.src = '/detect-os.js';
    document.body.append(s);
  });
</script>

<svelte:head>
  <title>Download, Koko</title>
  <meta name="description" content="Download Koko for Linux, Windows, Android and iPhone, or run the server yourself." />
</svelte:head>

<div class="prose">
  <h1>Download</h1>
  {#if assets.length}
    <p class="fine">Release {tag}. <a href="https://github.com/{repo}/releases/download/{tag}/SHA256SUMS">SHA-256 sums</a>, <a href="https://github.com/{repo}/releases/tag/{tag}">all files</a>.</p>
    <ul class="dl">
      {#each sorted as a}
        <li data-kind={a.kind}>
          <a href={a.url} title={a.sha256 ? 'sha256 ' + a.sha256 : a.name}>
            <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              {#if os[a.kind] === 'windows'}
                <path d="M3 5.5l7-1V11H3zM11 4.3l10-1.3v8H11zM3 13h7v6.5l-7-1zM11 13h10v8l-10-1.3z" />
              {:else if os[a.kind] === 'android'}
                <path d="M6 17v-5a6 6 0 0 1 12 0v5zM8.5 5.5L7 3M15.5 5.5L17 3" /><path d="M9.5 11v.01M14.5 11v.01" />
              {:else if os[a.kind] === 'ios'}
                <rect x="7" y="3" width="10" height="18" rx="2.5" /><path d="M11 18h2" />
              {:else}
                <path d="M12 3c-2.2 0-3.5 1.8-3.5 4.2 0 1.3-.4 2.2-1.2 3.4-1 1.4-1.8 2.9-1.8 4.9 0 2.2 1.3 3.5 3 3.9.6 1 1.8 1.6 3.5 1.6s2.9-.6 3.5-1.6c1.7-.4 3-1.7 3-3.9 0-2-.8-3.5-1.8-4.9-.8-1.2-1.2-2.1-1.2-3.4C15.5 4.8 14.2 3 12 3z" /><path d="M10.5 7v.01M13.5 7v.01" />
              {/if}
            </svg>
            <span class="name">{label(a)}</span>
            <span class="meta">{size(a.size)}</span>
          </a>
        </li>
      {/each}
    </ul>
    <p class="fine" id="detected" hidden></p>
  {:else if failed}
    <p>Could not reach GitHub to list the latest release. The files are on the <a href="{repoUrl}/releases/latest">releases page</a>.</p>
  {:else}
    <p>No release has been published yet, so there is nothing to download.</p>
  {/if}
  <h2>Install</h2>
  <ul class="fine">
    <li>Debian, Ubuntu: <code>sudo apt install ./koko_*_amd64.deb</code></li>
    <li>Fedora: <code>sudo dnf install ./koko-*.rpm</code></li>
    <li>AppImage: <code>chmod +x koko-x86_64.AppImage && ./koko-x86_64.AppImage</code></li>
    <li>Flatpak: <code>flatpak install --user koko-x86_64.flatpak</code></li>
    <li>Arch: save a PKGBUILD as <code>PKGBUILD</code> in an empty folder, run <code>makepkg -si</code>. Not on the AUR.</li>
    <li>iPhone: the .ipa is not signed, so iOS will not install it as is. Use TrollStore, a jailbreak, or sign it yourself with a sideloader. Built in CI, never run on a device.</li>
    <li>Windows: run the installer. It adds a Start menu entry and an optional desktop shortcut. Not code signed, so SmartScreen may warn.</li>
  </ul>
  <p class="fine">Linux packages add koko to the app menu. The tray icon needs a StatusNotifier host: KDE has one, GNOME needs the AppIndicator extension.</p>
  <h2>Build from source</h2>
  <p>You need Rust stable and a C compiler.</p>
  <pre><code>git clone {repoUrl || '<repository url>'}
cd koko
cargo build --release -p koko-server -p koko-client</code></pre>
  <p>The binaries are in <code>target/release</code>. <a href="/docs/self-hosting">Self-hosting guide</a>.</p>
</div>
