#!/usr/bin/env python3
"""Laggy Tetris solver.
1. POST /api/start -> token + 4 leaked xorshift128+ outputs (top 52 bits)
2. z3 recovers the RNG state (= the seed) -> whole game (bags + garbage holes) is predictable
3. planner (Rust, uses the real engine) beam-searches an action plan that clears 50 lines
4. wait for the 2s windows to 'flush', submit all windows at once, print the flag
Usage: python3 solve.py http://34.100.195.217:8081
"""
import json, subprocess, sys, time, os, urllib.request, urllib.error
from recover import recover, seed_hex

base = (sys.argv[1] if len(sys.argv) > 1 else "http://34.100.195.217:8081").rstrip("/")
here = os.path.dirname(os.path.abspath(__file__))
planner = os.environ.get("PLANNER", os.path.join(here, "target", "release", "planner"))

def post(path, body):
    req = urllib.request.Request(base + path, data=json.dumps(body).encode(),
                                 headers={"Content-Type": "application/json"}, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        try: return e.code, json.loads(e.read())
        except Exception: return e.code, {"error": "unreadable"}

t0 = time.time()
st, s = post("/api/start", {})
if st != 200:
    sys.exit(f"start failed: {st} {s}")
print("started; scores =", s["scores"], "deal =", s["deal"][:14] + "...")
a, b = recover(s["scores"])
seed = seed_hex(a, b)
print("recovered seed:", seed, "(%.1fs)" % (time.time() - t0))

# sanity: the planner re-derives the deal from the seed; it must equal the server's deal
info = subprocess.run([planner, "info", seed], capture_output=True, text=True).stdout.split("\n")
if info[0].strip() != s["deal"]:
    sys.exit("recovered state does not reproduce the deal - aborting (nothing submitted)")
print("deal matches server's deal -> RNG state is exact")

out = subprocess.run([planner, "plan", seed], capture_output=True, text=True)
if out.returncode != 0:
    sys.exit("planner failed: " + out.stdout + out.stderr)
windows = json.loads("[" + out.stdout.strip() + "]")
print("plan: %d windows, %d actions (%.1fs elapsed)" % (len(windows), sum(map(len, windows)), time.time() - t0))

need = len(windows) * s["window_ms"] / 1000.0
while time.time() - t0 < need + 0.3:
    time.sleep(0.05)
for attempt in range(40):
    st, r = post("/api/play", {"token": s["token"], "windows": windows})
    if st == 425:
        time.sleep(0.3); continue
    break
print("HTTP", st)
print(json.dumps(r, indent=1))
if r.get("flag"):
    print("\nFLAG:", r["flag"])
