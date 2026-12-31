# Putting the web client somewhere a person can open it

The web client is a static site that talks to a `koko-server` over HTTP and a WebSocket. It has never been deployed -
everything the repository proves about it was proved against a local server on this machine - so this page is what a
deploy would consist of, written so that the first one is one command and not a research project.

## What it is

- Source: `web/`, SvelteKit with `adapter-static`. `npm run build` writes the whole site to `web/build/`.
- The build also regenerates `web/src/lib/releases.json` from the latest GitHub release, so the download page's
  version, sizes and hashes are the shipped ones. That is why the page said v4.3.55 when it was built from v4.3.55.
- The site has no server of its own: no API routes, no functions, nothing to run. Any static host works.
- It reaches a koko server for everything: sign-in, channels, messages, files. The address is typed on the sign-in
  screen and kept in `localStorage` under `koko.server`.

## The one setting that bites

The server has to be told the site's origin, or the browser refuses every request:

```
KOKO_CORS_ORIGIN=https://chat.example.com koko-server
```

The server allows exactly that origin, and the file upload sends an `x-koko-name` header, which the preflight has to
allow too - it does, in both servers, and the conformance suite compares them so one cannot drift from the other.

## Three ways to put it up

**A static host, in front of a server somewhere.** Build, upload `web/build/` to any static host (Cloudflare Pages,
Netlify, GitHub Pages, an nginx on a VPS), then start a `koko-server` with `KOKO_CORS_ORIGIN` set to that host's
origin. For GitHub Pages specifically the site must be built with a `BASE_PATH` matching the repository path, because
Pages serves a project under `/<repo>/`:

```
cd web && BASE_PATH=/koko npm run build      # then publish web/build/ to gh-pages
```

**Behind the same origin as the server.** Put nginx or Caddy in front: serve `web/build/` at `/` and proxy `/api` and
`/ws` to the server. Then `KOKO_CORS_ORIGIN` can stay empty, because there is no cross-origin request at all - the
simplest arrangement, and the one least likely to break.

**On the machine where the server runs, for one person.** `python3 -m http.server` inside `web/build/`, with
`KOKO_CORS_ORIGIN=http://127.0.0.1:4173`. This is what the harnesses in this repository do, and it is how every frame
of the web client was taken.

## What a deploy would need from the person who owns it

A host and a domain, or an account on a static host; a `koko-server` the browser can reach, with TLS if it is not on
the same origin; and the origin setting above. Nothing in this repository can supply the first of those, which is why
the web is the one client that could be open to him today and is not.
