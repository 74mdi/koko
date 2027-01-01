#!/usr/bin/env bash
# Selftest for scripts/sim-proxy.py: the proxy the simulator job puts in front of the server so the appearance write
# is refused. Two things have to be true or the frames prove nothing - a PUT to the appearance route must be answered
# 500, and everything else must reach the real server unchanged. A proxy that refused everything would fail the app's
# sign-in and photograph the login screen; one that refused nothing would leave the footer promising the account.
set -u
tmp=$(mktemp -d); trap 'rm -rf "$tmp"; kill ${up:-} ${px:-} 2>/dev/null' EXIT
fails=0

# An upstream that answers 200 to everything and records what it was asked.
cat > "$tmp/up.py" <<'PY'
import json, sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
class H(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.0"
    def log_message(self, *a): pass
    def _go(self):
        n = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(n) if n else b""
        out = json.dumps({"method": self.command, "path": self.path, "body": body.decode("utf-8", "replace")}).encode()
        self.send_response(200); self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(out))); self.end_headers(); self.wfile.write(out)
    do_GET = do_PUT = do_POST = _go
ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), H).serve_forever()
PY
python3 "$tmp/up.py" 19080 2>"$tmp/up.log" & up=$!
python3 scripts/sim-proxy.py --listen 19081 --upstream http://127.0.0.1:19080 2>"$tmp/px.log" & px=$!
for i in $(seq 40); do python3 - <<'PY' && break
import socket, sys
try:
    socket.create_connection(("127.0.0.1", 19081), timeout=0.5).close()
except OSError:
    sys.exit(1)
PY
sleep 0.25; done

ask() { python3 - "$@" <<'PY'
import sys, urllib.request, urllib.error
method, path = sys.argv[1], sys.argv[2]
req = urllib.request.Request("http://127.0.0.1:19081" + path, data=b'{"theme":"dark"}' if method == "PUT" else None, method=method)
try:
    with urllib.request.urlopen(req, timeout=10) as r:
        print(r.status, r.read().decode())
except urllib.error.HTTPError as e:
    print(e.code, e.read().decode())
PY
}

out=$(ask PUT /api/appearance)
case "$out" in
  500*) echo "case 1 pass: PUT /api/appearance answered 500 -> $out" ;;
  *) echo "case 1 FAIL: expected 500 for the refused route, got '$out'"; fails=$((fails+1)) ;;
esac

out=$(ask GET /api/channels)
case "$out" in
  200*'"path": "/api/channels"'*) echo "case 2 pass: GET passed through to the server -> $out" ;;
  *) echo "case 2 FAIL: expected the upstream's 200 for /api/channels, got '$out'"; fails=$((fails+1)) ;;
esac

out=$(ask PUT /api/profile)
case "$out" in
  200*) echo "case 3 pass: a PUT on another route still reaches the server -> $out" ;;
  *) echo "case 3 FAIL: expected 200 for PUT /api/profile, got '$out'"; fails=$((fails+1)) ;;
esac

# Case 4: a WebSocket upgrade is tunnelled rather than answered by the proxy. Without this the app's event stream
# dies at the proxy and the frames are of a client that is not connected to anything.
cat > "$tmp/ws.py" <<'PY'
import socket, sys
s = socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
s.bind(("127.0.0.1", 19082)); s.listen(1)
c, _ = s.accept()
c.recv(65536)
c.sendall(b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n")
c.sendall(b"hello-from-upstream")
c.close()
PY
python3 "$tmp/ws.py" 2>"$tmp/ws.log" & ws=$!
python3 scripts/sim-proxy.py --listen 19083 --upstream http://127.0.0.1:19082 2>"$tmp/px2.log" & px2=$!
for i in $(seq 40); do python3 - <<'PY' && break
import socket, sys
try:
    socket.create_connection(("127.0.0.1", 19083), timeout=0.5).close()
except OSError:
    sys.exit(1)
PY
sleep 0.25; done
got=$(python3 - <<'PY'
import socket
s = socket.create_connection(("127.0.0.1", 19083), timeout=10)
s.sendall(b"GET /ws HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: aaa\r\nSec-WebSocket-Version: 13\r\n\r\n")
buf = b""
try:
    while b"hello-from-upstream" not in buf:
        d = s.recv(4096)
        if not d: break
        buf += d
except OSError:
    pass
print(buf.decode("utf-8", "replace").replace("\r\n", " | "))
PY
)
case "$got" in
  *101*hello-from-upstream*) echo "case 4 pass: the upgrade was tunnelled and the upstream's bytes arrived -> $got" ;;
  *) echo "case 4 FAIL: expected a 101 and the upstream's bytes through the tunnel, got '$got'"; fails=$((fails+1)) ;;
esac
kill $ws $px2 2>/dev/null

echo "sim-proxy: 4 cases, $fails failed"
[ "$fails" -eq 0 ]
