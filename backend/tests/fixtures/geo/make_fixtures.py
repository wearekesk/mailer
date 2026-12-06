#!/usr/bin/env python3
"""Generate the tiny MaxMind DB fixtures used by `services::geo` tests.

    python3 make_fixtures.py   # writes test-city.mmdb and test-country.mmdb

A minimal, dependency-free MMDB writer (format 2.0, IPv4 tree, 24-bit
records). The data is invented for tests; no third-party database content.
"""
import ipaddress
import os
import struct

HERE = os.path.dirname(os.path.abspath(__file__))


def ctrl(type_id, size):
    out = bytearray()
    if type_id <= 7:
        first = type_id << 5
        ext = None
    else:
        first = 0
        ext = type_id - 7
    if size < 29:
        out.append(first | size)
        tail = b""
    elif size < 285:
        out.append(first | 29)
        tail = bytes([size - 29])
    elif size < 65821:
        out.append(first | 30)
        tail = struct.pack(">H", size - 285)
    else:
        out.append(first | 31)
        tail = (size - 65821).to_bytes(3, "big")
    if ext is not None:
        out.append(ext)
    return bytes(out) + tail


def uint(type_id, v):
    b = v.to_bytes((v.bit_length() + 7) // 8, "big") if v else b""
    return ctrl(type_id, len(b)) + b


def enc(v, kind=None):
    if kind == "u16":
        return uint(5, v)
    if kind == "u32":
        return uint(6, v)
    if kind == "u64":
        return uint(9, v)
    if isinstance(v, bool):
        return ctrl(14, int(v))
    if isinstance(v, str):
        b = v.encode()
        return ctrl(2, len(b)) + b
    if isinstance(v, float):
        return ctrl(3, 8) + struct.pack(">d", v)
    if isinstance(v, int):
        return uint(6, v)
    if isinstance(v, list):
        return ctrl(11, len(v)) + b"".join(enc(x) for x in v)
    if isinstance(v, dict):
        out = ctrl(7, len(v))
        for k, x in v.items():
            if isinstance(x, tuple):
                x, kk = x
            else:
                kk = None
            out += enc(k) + enc(x, kk)
        return out
    raise TypeError(v)


def build(networks, database_type, path):
    # Trie: nodes[i] = [left, right]; entries are ("node", i) / ("data", j) / None.
    nodes = [[None, None]]
    data = []
    for cidr, record in networks:
        net = ipaddress.ip_network(cidr)
        bits = int(net.network_address)
        n = 0
        for depth in range(net.prefixlen):
            bit = (bits >> (31 - depth)) & 1
            if depth == net.prefixlen - 1:
                nodes[n][bit] = ("data", len(data))
            else:
                nxt = nodes[n][bit]
                if nxt is None:
                    nodes.append([None, None])
                    nxt = ("node", len(nodes) - 1)
                    nodes[n][bit] = nxt
                n = nxt[1]
        data.append(enc(record))
    node_count = len(nodes)
    offsets, pos = [], 0
    for d in data:
        offsets.append(pos)
        pos += len(d)

    def rec(r):
        if r is None:
            return node_count
        if r[0] == "node":
            return r[1]
        return node_count + 16 + offsets[r[1]]

    tree = b"".join(
        rec(a).to_bytes(3, "big") + rec(b).to_bytes(3, "big") for a, b in nodes
    )
    meta = enc(
        {
            "binary_format_major_version": (2, "u16"),
            "binary_format_minor_version": (0, "u16"),
            "build_epoch": (1765000000, "u64"),
            "database_type": database_type,
            "description": {"en": "Mailer test fixture"},
            "ip_version": (4, "u16"),
            "languages": ["en"],
            "node_count": (node_count, "u32"),
            "record_size": (24, "u16"),
        }
    )
    with open(path, "wb") as f:
        f.write(tree + b"\x00" * 16 + b"".join(data) + b"\xab\xcd\xefMaxMind.com" + meta)


def city(iso, country, region, name, tz, lat, lon):
    return {
        "city": {"names": {"en": name}},
        "country": {"iso_code": iso, "names": {"en": country}},
        "location": {"latitude": lat, "longitude": lon, "time_zone": tz},
        "subdivisions": [{"names": {"en": region}}],
    }


CITIES = [
    ("81.2.69.0/24", city("GB", "United Kingdom", "England", "London", "Europe/London", 51.5142, -0.0931)),
    ("2.125.160.0/24", city("DE", "Germany", "Berlin", "Berlin", "Europe/Berlin", 52.5244, 13.4105)),
    ("203.0.113.0/24", city("US", "United States", "California", "San Francisco", "America/Los_Angeles", 37.7749, -122.4194)),
]
COUNTRIES = [
    ("81.2.69.0/24", {"country": {"iso_code": "GB", "names": {"en": "United Kingdom"}}}),
    ("2.125.160.0/24", {"country": {"iso_code": "DE", "names": {"en": "Germany"}}}),
]

if __name__ == "__main__":
    build(CITIES, "Mailer-Test-City", os.path.join(HERE, "test-city.mmdb"))
    build(COUNTRIES, "Mailer-Test-Country", os.path.join(HERE, "test-country.mmdb"))
    print("ok")
