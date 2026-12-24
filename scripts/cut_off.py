#!/usr/bin/env python3
"""Runs a command on this computer with no network at all, other than the computer itself (ADM-9).

    scripts/cut_off.py scripts/e2e.sh

Needs root and Linux. The command gets a network of its own that leads nowhere, so whatever tries to
reach something outside, also a server's name, fails at once.
"""

import fcntl
import os
import socket
import struct
import sys

SIOCGIFFLAGS, SIOCSIFFLAGS, IFF_UP = 0x8913, 0x8914, 1

os.unshare(os.CLONE_NEWNET)
with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
    request = struct.pack("16sh14x", b"lo", 0)
    flags = struct.unpack("16sh14x", fcntl.ioctl(s, SIOCGIFFLAGS, request))[1]
    fcntl.ioctl(s, SIOCSIFFLAGS, struct.pack("16sh14x", b"lo", flags | IFF_UP))
# A check that finds the network after all would show nothing.
with open("/proc/net/route") as routes:
    ways = routes.read().splitlines()[1:]
if ways:
    sys.exit(f"There is still a way out: {ways}")
print("Cut off: this computer reaches only itself.", flush=True)
# Proxies are outside too.
for name in list(os.environ):
    if name.lower() in ("http_proxy", "https_proxy", "all_proxy"):
        del os.environ[name]
os.execvp(sys.argv[1], sys.argv[1:])
