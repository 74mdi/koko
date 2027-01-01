#!/usr/bin/env python3
"""A stand-in for the koko server that refuses one route and passes everything else through.

The settings footer's whole subject is what happens when the account write is refused. A flag inside the app that
pretends the write failed would prove the branch runs, not that the sentence is what a person sees when the server
says no. So the simulator job runs the real server and puts this in front of it, answering 500 to `PUT /api/appearance`
and forwarding every other request - including a WebSocket upgrade, which is tunnelled byte for byte, because a proxy
that silently breaks the event stream would be changing the app's state to test the footer.

Usage: scripts/sim-proxy.py --listen 8081 --upstream http://127.0.0.1:8080
"""
import argparse
import socket
import sys
import urllib.error
import urllib.parse
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

REFUSED = ("PUT", "/api/appearance")

parser = argparse.ArgumentParser()
parser.add_argument("--listen", type=int, default=8081)
parser.add_argument("--upstream", default="http://127.0.0.1:8080")
parser.add_argument("--refuse", default="/api/appearance", help="path whose PUT is answered 500; empty disables")
args = parser.parse_args()
UPSTREAM = args.upstream.rstrip("/")
UP = urllib.parse.urlsplit(UPSTREAM)
REFUSE_PATH = args.refuse


def tunnel(handler, head: bytes) -> None:
    """Hand a WebSocket upgrade to the upstream and pump bytes both ways until either side closes."""
    up = socket.create_connection((UP.hostname, UP.port or 80), timeout=30)
    up.sendall(head)
    down = handler.connection
    import selectors

    sel = selectors.DefaultSelector()
    sel.register(up, selectors.EVENT_READ, "up")
    sel.register(down, selectors.EVENT_READ, "down")
    try:
        while True:
            ready = sel.select(timeout=60)
            if not ready:
                break
            for key, _ in ready:
                try:
                    data = key.fileobj.recv(65536)
                except OSError:
                    data = b""
                if not data:
                    return
                (down if key.data == "up" else up).sendall(data)
    finally:
        try:
            up.close()
        except OSError:
            pass


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.0"
    server_version = "koko-sim-proxy"

    def log_message(self, fmt, *a):
        sys.stderr.write("sim-proxy: " + (fmt % a) + "\n")
        sys.stderr.flush()

    def _relay(self):
        n = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(n) if n else b""
        path = self.path.split("?")[0]

        if self.headers.get("Upgrade", "").lower() == "websocket":
            head = f"{self.command} {self.path} {self.request_version}\r\n".encode()
            for k, v in self.headers.items():
                head += f"{k}: {v}\r\n".encode()
            head += b"\r\n"
            sys.stderr.write(f"sim-proxy: tunnelling {self.command} {path}\n")
            sys.stderr.flush()
            tunnel(self, head)
            return

        if REFUSE_PATH and self.command == "PUT" and path == REFUSE_PATH:
            payload = b'{"error":"the harness refused this write"}'
            self.send_response(500)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(payload)))
            self.end_headers()
            self.wfile.write(payload)
            sys.stderr.write(f"sim-proxy: refused {self.command} {path}\n")
            sys.stderr.flush()
            return

        req = urllib.request.Request(UPSTREAM + self.path, data=body or None, method=self.command)
        for k, v in self.headers.items():
            if k.lower() in ("host", "content-length", "connection", "accept-encoding"):
                continue
            req.add_header(k, v)
        try:
            with urllib.request.urlopen(req, timeout=60) as r:
                data = r.read()
                self.send_response(r.status)
                for k, v in r.headers.items():
                    if k.lower() in ("transfer-encoding", "connection", "content-length"):
                        continue
                    self.send_header(k, v)
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)
        except urllib.error.HTTPError as e:
            data = e.read()
            self.send_response(e.code)
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
        except Exception as e:  # upstream down: say so rather than pretending
            self.send_response(502)
            self.send_header("Content-Length", "0")
            self.end_headers()
            sys.stderr.write(f"sim-proxy: upstream error for {self.command} {path}: {e}\n")
            sys.stderr.flush()

    do_GET = do_POST = do_PUT = do_DELETE = do_PATCH = _relay


if __name__ == "__main__":
    srv = ThreadingHTTPServer(("127.0.0.1", args.listen), Handler)
    sys.stderr.write(f"sim-proxy: listening on {args.listen}, upstream {UPSTREAM}, refusing PUT {REFUSE_PATH}\n")
    sys.stderr.flush()
    srv.serve_forever()
