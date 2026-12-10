#!/usr/bin/env python3
import argparse, socket, time

def main():
    ap = argparse.ArgumentParser(description="Send raw binary bytes to JC-OS loadbin over QEMU TCP serial")
    ap.add_argument("file", help="binary file to send")
    ap.add_argument("--host", default="127.0.0.1")
    ap.add_argument("--port", type=int, default=4444)
    ap.add_argument("--wait", type=float, default=0.5, help="seconds to wait before sending")
    ap.add_argument("--hex", action="store_true", help="send hex ASCII instead of raw bytes")
    args = ap.parse_args()

    data = open(args.file, "rb").read()
    payload = data.hex().encode() if args.hex else data
    print(f"Connecting to {args.host}:{args.port} ...")
    s = socket.create_connection((args.host, args.port), timeout=5)
    time.sleep(args.wait)  # let user type `loadbin name <size> [hex]` in JC-OS first
    s.sendall(payload)
    s.close()
    print(f"Sent {len(data)} bytes ({'hex' if args.hex else 'raw'}).")

if __name__ == "__main__":
    main()
