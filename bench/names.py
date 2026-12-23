#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
import os
import socket
import struct
import sys
import threading

FOUND = b"222\0"
FAILED = b"401\0"


def answer(question: str) -> bytes:
    name, *words = question.split(" ")
    if name != "getaddrinfo" or len(words) < 6:
        return FAILED + struct.pack(">I", 0)
    host, service = (None if word == "^" else word for word in words[:2])
    flags, _family, kind, protocol = (max(int(word), 0) for word in words[2:6])
    try:
        found = socket.getaddrinfo(host, service, socket.AF_INET, socket.SOCK_STREAM)
    except OSError as error:
        return FAILED + struct.pack(">I", (error.errno or 0) & 0xFFFFFFFF)
    kinds = [(kind, protocol)] if kind else [(socket.SOCK_STREAM, 6), (socket.SOCK_DGRAM, 17)]
    canonical = (host or "localhost").encode() + b"\0" if flags & socket.AI_CANONNAME else b""
    reply = FOUND
    for address, port in dict.fromkeys(one[4] for one in found):
        for kind, protocol in kinds:
            where = struct.pack("=H", socket.AF_INET) + struct.pack(">H", port)
            where += socket.inet_aton(address) + bytes(8)
            reply += struct.pack(">6I", 1, flags, socket.AF_INET, kind, protocol, len(where)) + where
            reply += struct.pack(">I", len(canonical)) + canonical
            canonical = b""
    return reply + struct.pack(">I", 0)


def serve(client: socket.socket) -> None:
    with client:
        asked = b""
        while not asked.endswith(b"\0"):
            part = client.recv(4096)
            if not part:
                return
            asked += part
        client.sendall(answer(asked[:-1].decode()))


def main() -> None:
    path = os.path.join(sys.argv[1], "names")
    if os.path.exists(path):
        os.remove(path)
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as server:
        server.bind(path)
        os.chmod(path, 0o666)
        server.listen()
        while True:
            threading.Thread(target=serve, args=(server.accept()[0],), daemon=True).start()


if __name__ == "__main__":
    main()
