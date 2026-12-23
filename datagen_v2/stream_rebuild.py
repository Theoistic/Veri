"""Optional faster R3 rebuild with the veri_stream helper in this folder."""
import sys
from pathlib import Path
import struct
import subprocess
from functools import lru_cache

from rebuild import rebuild, core, gen


def install(proc):
    @lru_cache(maxsize=30000)
    def evaluate(prog, setup=""):
        p, s = prog.strip().encode(), setup.encode()
        proc.stdin.write(struct.pack('<II',len(p),len(s))+p+s)
        proc.stdin.flush()
        n, = struct.unpack('<I',proc.stdout.read(4))
        data = proc.stdout.read(n)
        if len(data)!=n: raise RuntimeError("truncated Veri result")
        text = data.decode().strip()
        if "lookup(" in prog and setup:
            body, _, last = text.rpartition("\n")
            if body and last.startswith("evidence: "):
                return (body[:core.MAX_LOOKUP_CHARS] + " ..." if len(body)>core.MAX_LOOKUP_CHARS else body) + "\n" + last
            return text[:core.MAX_LOOKUP_CHARS] + " ..." if len(text) > core.MAX_LOOKUP_CHARS else text
        return text[:core.MAX_RESULT_CHARS] + " ..." if len(text)>core.MAX_RESULT_CHARS else text
    gen.run_veri = core.run_veri = evaluate


if __name__ == "__main__":
    exe,level,inputs,dest = sys.argv[1:]
    with subprocess.Popen([exe],stdin=subprocess.PIPE,stdout=subprocess.PIPE) as worker:
        install(worker)
        rebuild(int(level),Path(inputs),Path(dest))
