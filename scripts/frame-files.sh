#!/usr/bin/env bash
set -eu
# Frames and RSS for a channel with N attachments. SKIP_FILES=1 seeds the same N messages with no files, which is the
# baseline the image number is compared against.
pkill -x koko-server || true
pkill -x koko-client || true
pkill -x Xvfb || true
sleep 1
R=$(cd "$(dirname "$0")/.." && pwd)
CLIENT=${1:-$R/target/debug/koko-client}
PREFIX=${2:-files}
N=${3:-50}
D=/tmp/frame20
rm -rf $D && mkdir -p $D/data $D/shots $D/files
cd $D
KOKO_FILES=$D/files KOKO_DB=$D/sim.db KOKO_BIND=127.0.0.1:8124 ${SERVER:-$R/target/release/koko-server} > server.log 2>&1 &
for i in $(seq 40); do sleep 0.5; if (exec 3<>/dev/tcp/127.0.0.1:8124) 2>/dev/null; then break; fi; done
tok=$(curl -fsS -X POST http://127.0.0.1:8124/api/register -H 'content-type: application/json' -d '{"username":"alice","password":"password123"}' | python3 -c 'import json,sys;print(json.load(sys.stdin)["token"])')
sid=$(curl -fsS -X POST http://127.0.0.1:8124/api/servers -H "authorization: Bearer $tok" -H 'content-type: application/json' -d '{"name":"desk"}' | python3 -c 'import json,sys;print(json.load(sys.stdin)["server_id"])')
curl -fsS -X POST http://127.0.0.1:8124/api/servers/$sid/channels -H "authorization: Bearer $tok" -H 'content-type: application/json' -d '{"name":"general"}' >/dev/null
python3 - <<'SEED'
# Test images: 50 320x240 PNGs at /tmp/img (see scripts/make-test-images.py).
# Seeded straight into the database and the blob directory: the upload route is rate limited to 10 a minute by design,
# and what this run measures is drawing and downloading N files, not uploading them.
import sqlite3, hashlib, os, time, shutil
D = "/tmp/frame20"
conn = sqlite3.connect(f"{D}/sim.db")
cid = conn.execute("select id from channels limit 1").fetchone()[0]
me = conn.execute("select id from users where username='alice'").fetchone()[0]
n = int(os.environ.get("N", "50"))
files = not os.environ.get("SKIP_FILES")
for i in range(n):
    p = f"/tmp/img/shot{i:02d}.png"
    data = open(p, "rb").read()
    sha = hashlib.sha256(data).hexdigest()
    now = int(time.time() * 1000) + i * 1000
    if files:
        shutil.copyfile(p, f"{D}/files/{sha}")
        conn.execute("insert or ignore into blobs(sha256,size,created) values(?,?,?)", (sha, len(data), now // 1000))
    cur = conn.execute("insert into messages(channel_id,author_id,client_id,content,created,deleted) values(?,?,?,?,?,0)",
                       (cid, me, f"seed-{i}", f"picture {i+1}", now))
    if files:
        conn.execute("insert into attachments(message_id,name,mime,size,sha256,created) values(?,?,?,?,?,?)",
                     (cur.lastrowid, f"shot{i:02d}.png", "image/png", len(data), sha, now))
conn.commit()
print("seeded", n, "messages", "with" if files else "without", "attachments")
SEED
Xvfb :99 -screen 0 1400x900x24 > xvfb.log 2>&1 &
sleep 1
export DISPLAY=:99
TZ=Africa/Casablanca KOKO_DATA_DIR=$D/data $CLIENT > client.log 2>&1 &
CPID=$!
sleep 8
W=$(xdotool search --name koko | head -1 || true)
xdotool windowfocus $W 2>/dev/null || true
xdotool windowraise $W 2>/dev/null || true
xdotool mousemove 550 300 click 1; sleep 0.5; xdotool key --clearmodifiers ctrl+a; sleep 0.2; xdotool type --window $W --delay 30 'http://127.0.0.1:8124'
xdotool mousemove 550 356 click 1; sleep 0.5; xdotool type --window $W --delay 30 'alice'
xdotool mousemove 550 410 click 1; sleep 0.5; xdotool type --window $W --delay 30 'password123'
sleep 0.3
xdotool mousemove 550 468 click 1
sleep 8
xdotool mousemove 120 61 click 1
sleep 3
RSS_START=$(awk '/VmRSS/{print $2}' /proc/$CPID/status 2>/dev/null || echo none)
sleep 18
ALIVE=$(kill -0 $CPID 2>/dev/null && echo yes || echo no)
RSS_END=$(awk '/VmRSS/{print $2}' /proc/$CPID/status 2>/dev/null || echo none)
xwd -display :99 -root -out $D/shots/$PREFIX-images.xwd 2>/dev/null || true
echo "client_pid=$CPID alive=$ALIVE rss_after_login_kb=$RSS_START rss_settled_kb=$RSS_END"
echo "cached_bytes=$(du -sb $D/data/files 2>/dev/null | cut -f1) cached_files=$(ls $D/data/files 2>/dev/null | wc -l)"
echo "--- client log"; tail -4 client.log
