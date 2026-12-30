import adapter from '@sveltejs/adapter-static';

export default {
  kit: {
    adapter: adapter({ pages: 'build', assets: 'build', fallback: undefined, strict: true }),
    // CSP without inline scripts: SvelteKit hashes its own bootstrap script.
    csp: {
      mode: 'hash',
      directives: {
        'default-src': ['self'],
        'script-src': ['self'],
        'style-src': ['self'],
        // SvelteKit's screen-reader route announcer sets one fixed inline style. Allow exactly that hash, nothing else.
        'style-src-attr': ['unsafe-hashes', 'sha256-S8qMpvofolR8Mpjy4kQvEm7m1q8clzU4dfDH0AmvZjo='],
        // A picture on a message is served by the server the user chose, not by this origin, so images need the same
        // latitude connect-src already has. Without it the browser refuses the file the app just fetched a signed link
        // for: the element renders and the picture never arrives, which is what a headless run showed.
        'img-src': ['self', 'data:', 'https:', 'http:'],
        'font-src': ['self'],
        // http: and ws: are here because the server address is the user's to choose, including a LAN box. Browsers still block plain http from an https page, see mixedContent().
        'connect-src': ['self', 'https:', 'wss:', 'http:', 'ws:'],
        'object-src': ['none'],
        'base-uri': ['none'],
        'frame-ancestors': ['none'],
        'form-action': ['self']
      }
    }
  }
};
