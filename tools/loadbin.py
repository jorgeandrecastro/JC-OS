#!/usr/bin/env python3
import argparse, socket, time

def main():
    ap = argparse.ArgumentParser(description="Send raw binary bytes to JC-OS loadbin over QEMU TCP serial")
    ap.add_argument("file", help="binary file to send")
    ap.add_argument("--host", default="127.0.0.1")
    ap.add_argument("--port", type=int, default=4444)
    ap.add_argument("--wait", type=float, default=0.5, help="seconds to wait before sending")
    args = ap.parse_args()

    data = open(args.file, "rb").read()
    print(f"Connecting to {args.host}:{args.port} ...")
    s = socket.create_connection((args.host, args.port), timeout=5)
    time.sleep(args.wait)  # let user type `loadbin name <size>` in JC-OS first
    s.sendall(data)
    s.close()
    print(f"Sent {len(data)} bytes. Now JC-OS should confirm load.")

if __name__ == "__main__":
    main()
