<script lang="ts">
  import { onMount, tick } from 'svelte';
  import releases from '$lib/releases.json';
  import { repoUrl } from '$lib/links';
  import { latest, type Asset } from '$lib/releases';
  // The list built into the site is the starting point. The page then asks GitHub for the newest release, so a new tag shows up without a redeploy.
  let assets = $state(releases.assets as Asset[]);
  let tag = $state(releases.tag as string | null);
  let failed = $state(false);
  const labels: Record<string, string> = { flatpak: 'Flatpak', deb: 'Debian, Ubuntu (deb)', rpm: 'Fedora, openSUSE (rpm)', arch: 'Arch Linux (PKGBUILD, see below)', exe: 'Windows installer', appimage: 'AppImage', apk: 'Android (APK)' };
  const mb = (n: number) => (n < 1048576 ? Math.max(1, Math.round(n / 1024)) + ' KB' : (n / 1048576).toFixed(1) + ' MB');
  onMount(async () => {
    const repo = releases.repo ?? repoUrl.replace(/^https:\/\/github\.com\//, '');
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
  <meta name="description" content="Download Koko for Linux, Windows and Android, or run the server yourself." />
</svelte:head>

<div class="prose">
  <h1>Download</h1>
  {#if assets.length}
    <p>Release {tag}. Check the SHA-256 after downloading.</p>
    <ul class="pk">
      {#each assets as a}
        <li data-kind={a.kind}>
          <span>{labels[a.kind]}</span>
          <a href={a.url}>{a.name}</a>
          <span>{mb(a.size)}</span>
          <span class="sum">{a.sha256 ? 'sha256 ' + a.sha256 : 'no checksum published for this file'}</span>
        </li>
      {/each}
    </ul>
    <p class="fine" id="detected" hidden></p>
  {:else if failed}
    <p>Could not reach GitHub to list the latest release. The files are on the <a href="{repoUrl}/releases/latest">releases page</a>.</p>
  {:else}
    <p>No release has been published yet, so there is nothing to download. This page lists packages from the latest GitHub release when the site is built.</p>
  {/if}
  <h2>Install notes</h2>
  <ul>
    <li>Debian, Ubuntu: <code>sudo apt install ./koko_*_amd64.deb</code></li>
    <li>Fedora: <code>sudo dnf install ./koko-*.rpm</code></li>
    <li>AppImage: <code>chmod +x koko-x86_64.AppImage && ./koko-x86_64.AppImage</code></li>
    <li>Flatpak: <code>flatpak install --user koko-x86_64.flatpak</code>, then <code>flatpak run chat.koko.koko</code></li>
    <li>Arch: download <code>PKGBUILD-koko-bin</code> (prebuilt) or <code>PKGBUILD-koko</code> (builds from source), save it as <code>PKGBUILD</code> in an empty folder and run <code>makepkg -si</code>. It is not on the AUR yet.</li>
    <li>Windows: run the installer. It adds a Start menu entry, and a desktop shortcut if you leave that box ticked. It is not code signed, so SmartScreen may warn.</li>
  </ul>
  <p>The Linux packages put koko in your app menu. The tray icon needs a StatusNotifier host: KDE has one, GNOME needs the AppIndicator extension.</p>
  <h2>Build from source</h2>
  <p>You need Rust stable and a C compiler.</p>
  <pre><code>git clone {repoUrl || '<repository url>'}
cd koko
cargo build --release -p koko-server -p koko-client</code></pre>
  <p>The binaries are in <code>target/release</code>. <a href="/docs/self-hosting">Self-hosting guide</a>.</p>
</div>
