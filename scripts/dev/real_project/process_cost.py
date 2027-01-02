"""What a running process has cost so far: its memory now and at its peak, and its processor time.

Windows and Linux. On another system `cost` returns None, and a caller says that it was not measured.
"""
from __future__ import annotations

import os
import sys
from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class Cost:
    memory_mb: float
    peak_mb: float
    processor_seconds: float


def cost(process_id: int) -> Cost | None:
    if sys.platform == "win32":
        return _windows(process_id)
    if sys.platform.startswith("linux"):
        return _linux(process_id)
    return None


def _windows(process_id: int) -> Cost | None:
    import ctypes
    import ctypes.wintypes as types

    class Counters(ctypes.Structure):
        _fields_ = [("size", types.DWORD), ("faults", types.DWORD)] + [
            (name, ctypes.c_size_t) for name in
            ("peak", "now", "paged_peak", "paged", "nonpaged_peak", "nonpaged", "committed", "committed_peak")]

    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.OpenProcess.restype = types.HANDLE
    kernel.CloseHandle.argtypes = [types.HANDLE]
    kernel.K32GetProcessMemoryInfo.argtypes = [types.HANDLE, ctypes.POINTER(Counters), types.DWORD]
    kernel.GetProcessTimes.argtypes = [types.HANDLE] + [ctypes.POINTER(types.FILETIME)] * 4
    handle = kernel.OpenProcess(0x0400, False, process_id)  # PROCESS_QUERY_INFORMATION
    if not handle:
        return None
    try:
        counters = Counters()
        counters.size = ctypes.sizeof(Counters)
        times = [types.FILETIME() for _ in range(4)]
        if not (kernel.K32GetProcessMemoryInfo(handle, ctypes.byref(counters), counters.size)
                and kernel.GetProcessTimes(handle, *[ctypes.byref(time) for time in times])):
            return None
    finally:
        kernel.CloseHandle(handle)
    used = sum((time.dwHighDateTime << 32) + time.dwLowDateTime for time in times[2:])
    return Cost(counters.now / 2**20, counters.peak / 2**20, used / 1e7)


def _linux(process_id: int) -> Cost | None:
    try:
        status = Path(f"/proc/{process_id}/status").read_text(encoding="utf-8")
        ticks = Path(f"/proc/{process_id}/stat").read_text(encoding="utf-8").rsplit(")", 1)[1].split()
    except OSError:
        return None
    kilobytes = {line.split(":")[0]: int(line.split()[1]) for line in status.splitlines()
                 if line.startswith(("VmRSS", "VmHWM"))}
    # Fields 14 and 15 of the line, which are 11 and 12 after the name: user and system time.
    used = (int(ticks[11]) + int(ticks[12])) / os.sysconf("SC_CLK_TCK")
    return Cost(kilobytes.get("VmRSS", 0) / 1024, kilobytes.get("VmHWM", 0) / 1024, used)
