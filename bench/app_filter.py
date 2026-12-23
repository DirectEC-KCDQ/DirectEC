# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""Writes the filter of system calls that Android puts on its applications.

usage: app_filter.py <libandroid_runtime.so of the phone, ARM64> <file for bwrap --seccomp>

The library holds the table of the calls allowed. Its function `set_app_seccomp_filter`
surrounds it with the same instructions as here."""

import struct
import sys

AARCH64 = 0xC00000B7
LOAD, JUMP_IF_EQUAL, RETURN = 0x20, 0x15, 0x06
TRAP = 0x00030000


def places(library, wanted):
    """Offsets of the symbols `wanted`, exported by `library`."""
    segments, headers = struct.unpack_from("<QQ", library, 32)
    segment_size, segment_count, header_size, header_count = struct.unpack_from("<HHHH", library, 54)
    loaded = [struct.unpack_from("<IIQQQQ", library, segments + i * segment_size) for i in range(segment_count)]
    sections = [struct.unpack_from("<IIQQQQIIQQ", library, headers + i * header_size) for i in range(header_count)]
    table = next(section for section in sections if section[1] == 11)
    names = sections[table[6]][4]
    found = {}
    for name, _, _, _, address, _ in struct.iter_unpack("<IBBHQQ", library[table[4]:table[4] + table[5]]):
        name = library[names + name:library.index(b"\0", names + name)].decode()
        if name in wanted:
            found[name] = next(s[2] + address - s[3] for s in loaded if s[0] == 1 and s[3] <= address < s[3] + s[5])
    return found


def main(source, output):
    library = open(source, "rb").read()
    found = places(library, ("arm64_app_filter", "arm64_app_filter_size"))
    count, = struct.unpack_from("<Q", library, found["arm64_app_filter_size"])
    table = library[found["arm64_app_filter"]:][:count * 8]
    program = struct.pack("<HBBI", LOAD, 0, 0, 4)  # architecture
    program += struct.pack("<HBBI", JUMP_IF_EQUAL, 1, 0, AARCH64)
    program += struct.pack("<HBBI", RETURN, 0, 0, TRAP)
    program += struct.pack("<HBBI", LOAD, 0, 0, 0)  # number of the call
    program += table + struct.pack("<HBBI", RETURN, 0, 0, TRAP)
    open(output, "wb").write(program)
    print(f"{count} instructions in the table of Android")


if __name__ == "__main__":
    main(*sys.argv[1:])
