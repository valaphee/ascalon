import struct
import sys
from pathlib import Path

import pefile

path = Path(sys.argv[1])
data = path.read_bytes()

pe = pefile.PE(data=data)

section = next(
    section for section in pe.sections if section.Name.rstrip(b"\0") == b".rdata"
)

DH_PARAMS_SIZE = 136

v = 1
g = 4

pos = next(
    pos
    for pos in range(
        section.PointerToRawData,
        section.PointerToRawData + section.SizeOfRawData - DH_PARAMS_SIZE + 1,
    )
    if struct.unpack_from("<II", data, pos) == (v, g)
    and data[pos + 8 : pos + DH_PARAMS_SIZE].count(0) <= 3
)

Path("dh_params.bin").write_bytes(data[pos : pos + DH_PARAMS_SIZE])
