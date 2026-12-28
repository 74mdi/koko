# Server routes: the parts that bite a script

## Invites

`POST /api/servers/:id/invites` mints a code. The reply is `{"code": "..."}` - there is no name, and the code is
not readable again from any route.

`POST /api/servers/:id/invites/delete` takes **the code**, not the invite's name:

```json
{"code": "087c89aacc40"}
```

Leave `code` out (or send `{}`) to kill every code on the server. The reply is `{"deleted": N}`.

`{"deleted": 0}` means nothing matched. It is not an error and the route answers 200: it is what a wrong or
already-revoked code looks like. Read the count before believing a revoke happened - the first attempt at this
sent the invite's name instead of the code, got `{"deleted": 0}`, and the code still let a new user join. It
reads exactly like a revoked invite that still works, which is the most alarming thing it could look like.

Proved against the v4.3.16 server: a fresh user joins with a live code (200), the code is revoked by code
(`{"deleted": 1}`), and the same user's next join is refused with 404 `{"error":"not found"}`.
