<script lang="ts">
  import Icon from "./Icon.svelte";

  const cmd = "curl -fsSL https://kokoz.pages.dev/install.sh | sudo bash";
  // This component is used on the site's home page, and the site's routes are prerendered with csr = false - no
  // Svelte runtime, so a handler written here would never run. The button carried a handler that could not exist,
  // and it claimed "Copied" without checking even where it could have. `static/copy.js` is the handler now, and the
  // label is its to change.
</script>

<svelte:head><script src="/copy.js" defer></script></svelte:head>
<div class="install">
  <code>{cmd}</code>
  <button type="button" data-copy={cmd} aria-label="Copy the command">
    <Icon name="copy" />
    <span>Copy</span>
  </button>
</div>

<style>
  .install {
    display: flex;
    align-items: center;
    gap: var(--s2);
    max-width: 100%;
    width: fit-content;
    margin: var(--s4) auto 0;
    padding: var(--s2) var(--s2) var(--s2) var(--s4);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-md);
  }
  code {
    background: none;
    padding: 0;
    overflow-x: auto;
    white-space: nowrap;
    scrollbar-width: none;
  }
  code::-webkit-scrollbar {
    display: none;
  }
  button {
    display: inline-flex;
    align-items: center;
    gap: var(--s2);
    flex: none;
    min-height: 36px;
    padding: 0 var(--s3);
    border: 0;
    border-radius: var(--r-md);
    background: var(--ink);
    color: var(--bg);
    font: inherit;
    font-weight: 500;
    cursor: pointer;
  }
  button:hover {
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--ink) 18%, transparent);
  }
</style>
