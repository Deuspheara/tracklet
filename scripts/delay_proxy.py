#!/usr/bin/env python3
"""A TCP proxy that holds back what it forwards, to measure with a database further away.

Usage: delay_proxy.py <listen port> <target host:port> <round trip, ms>
Half the round trip is added in each direction; order and connections are kept.
"""
import asyncio
import sys


async def pipe(reader, writer, delay):
    held = asyncio.Queue()

    async def send():
        loop = asyncio.get_running_loop()
        while True:
            due, chunk = await held.get()
            wait = due - loop.time()
            if wait > 0:
                await asyncio.sleep(wait)
            if not chunk:
                break
            writer.write(chunk)
            await writer.drain()
        writer.close()

    sending = asyncio.create_task(send())
    loop = asyncio.get_running_loop()
    try:
        while chunk := await reader.read(65536):
            held.put_nowait((loop.time() + delay, chunk))
    except ConnectionError:
        pass
    held.put_nowait((loop.time() + delay, b""))
    try:
        await sending
    except ConnectionError:
        pass


async def main():
    listen, target, round_trip = sys.argv[1], sys.argv[2], float(sys.argv[3])
    host, port = target.rsplit(":", 1)
    delay = round_trip / 2000

    async def serve(reader, writer):
        up_reader, up_writer = await asyncio.open_connection(host, int(port))
        await asyncio.gather(pipe(reader, up_writer, delay), pipe(up_reader, writer, delay))

    server = await asyncio.start_server(serve, "127.0.0.1", int(listen))
    async with server:
        await server.serve_forever()


asyncio.run(main())
