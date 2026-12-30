#!/usr/bin/env python3
# Slow, flaky link for sync tests (docs/testing/cloud-sync-matrix.md): python3 slow_proxy.py <port> <bytes per second> <mean seconds a connection lives>
# A CONNECT proxy for a slow, flaky link: all traffic shares RATE bytes/s (both ways together),
# and every connection is cut after a random lifetime (exponential, mean DROP seconds).
import asyncio, random, sys, time
PORT, RATE, DROP = int(sys.argv[1]), int(sys.argv[2]), float(sys.argv[3])
stats = {"conns": 0, "cut": 0, "bytes": 0}
class Bucket:
    def __init__(s, rate): s.rate, s.tokens, s.t = rate, 0.0, time.monotonic(); s.lock = asyncio.Lock()
    async def take(s, n):
        async with s.lock:
            while True:
                now = time.monotonic(); s.tokens = min(s.rate, s.tokens + (now - s.t) * s.rate); s.t = now
                if s.tokens >= n: s.tokens -= n; return
                await asyncio.sleep((n - s.tokens) / s.rate)
bucket = Bucket(RATE)
async def pipe(r, w, deadline):
    try:
        while True:
            left = deadline - time.monotonic()
            if left <= 0: raise TimeoutError
            data = await asyncio.wait_for(r.read(1024), left)
            if not data: break
            await bucket.take(len(data)); stats["bytes"] += len(data)
            w.write(data); await w.drain()
    except TimeoutError: stats["cut"] += 1
    except Exception: pass
    finally:
        try: w.close()
        except Exception: pass
async def handle(cr, cw):
    try:
        line = await cr.readline(); host, port = line.split()[1].decode().split(":")
        while (await cr.readline()) not in (b"\r\n", b""): pass
        ur, uw = await asyncio.open_connection(host, int(port))
        cw.write(b"HTTP/1.1 200 Connection established\r\n\r\n"); await cw.drain()
        stats["conns"] += 1
        deadline = time.monotonic() + random.expovariate(1 / DROP)
        await asyncio.gather(pipe(cr, uw, deadline), pipe(ur, cw, deadline))
    except Exception: cw.close()
async def report():
    while True:
        await asyncio.sleep(30); print(f"conns {stats['conns']} cut {stats['cut']} bytes {stats['bytes']}", flush=True)
async def main():
    srv = await asyncio.start_server(handle, "127.0.0.1", PORT)
    asyncio.create_task(report())
    async with srv: await srv.serve_forever()
asyncio.run(main())
