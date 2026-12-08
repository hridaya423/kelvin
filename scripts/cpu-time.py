#!/usr/bin/env python3
"""Runs a command and prints its wall time, CPU seconds (user+kernel, all child processes) and peak memory.

CPU seconds do not depend on how loaded the machine is, wall time does.
Usage: cpu-time.py [--label NAME] -- command args...
Appends one JSON line to $KELVIN_CPU_LOG when that variable is set.
"""
import json
import os
import subprocess
import sys
import time


def run_windows(command):
    import ctypes
    from ctypes import wintypes

    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.CreateJobObjectW.restype = wintypes.HANDLE
    kernel.GetCurrentProcess.restype = wintypes.HANDLE
    kernel.AssignProcessToJobObject.argtypes = [wintypes.HANDLE, wintypes.HANDLE]

    class Basic(ctypes.Structure):
        _fields_ = [
            ("TotalUserTime", ctypes.c_longlong),
            ("TotalKernelTime", ctypes.c_longlong),
            ("ThisPeriodTotalUserTime", ctypes.c_longlong),
            ("ThisPeriodTotalKernelTime", ctypes.c_longlong),
            ("TotalPageFaultCount", wintypes.DWORD),
            ("TotalProcesses", wintypes.DWORD),
            ("ActiveProcesses", wintypes.DWORD),
            ("TotalTerminatedProcesses", wintypes.DWORD),
        ]

    class IoCounters(ctypes.Structure):
        _fields_ = [(name, ctypes.c_ulonglong) for name in ("r", "w", "o", "rb", "wb", "ob")]

    class BasicLimit(ctypes.Structure):
        _fields_ = [
            ("PerProcessUserTimeLimit", ctypes.c_longlong),
            ("PerJobUserTimeLimit", ctypes.c_longlong),
            ("LimitFlags", wintypes.DWORD),
            ("MinimumWorkingSetSize", ctypes.c_size_t),
            ("MaximumWorkingSetSize", ctypes.c_size_t),
            ("ActiveProcessLimit", wintypes.DWORD),
            ("Affinity", ctypes.c_size_t),
            ("PriorityClass", wintypes.DWORD),
            ("SchedulingClass", wintypes.DWORD),
        ]

    class Extended(ctypes.Structure):
        _fields_ = [
            ("BasicLimitInformation", BasicLimit),
            ("IoInfo", IoCounters),
            ("ProcessMemoryLimit", ctypes.c_size_t),
            ("JobMemoryLimit", ctypes.c_size_t),
            ("PeakProcessMemoryUsed", ctypes.c_size_t),
            ("PeakJobMemoryUsed", ctypes.c_size_t),
        ]

    job = kernel.CreateJobObjectW(None, None)
    if not kernel.AssignProcessToJobObject(job, kernel.GetCurrentProcess()):
        raise OSError(ctypes.get_last_error(), "AssignProcessToJobObject")
    start = time.monotonic()
    status = subprocess.run(command).returncode
    wall = time.monotonic() - start
    basic = Basic()
    kernel.QueryInformationJobObject(job, 1, ctypes.byref(basic), ctypes.sizeof(basic), None)
    extended = Extended()
    kernel.QueryInformationJobObject(job, 9, ctypes.byref(extended), ctypes.sizeof(extended), None)
    return {
        "status": status,
        "wall_s": wall,
        "user_s": basic.TotalUserTime / 1e7,
        "kernel_s": basic.TotalKernelTime / 1e7,
        "processes": basic.TotalProcesses,
        "peak_job_mb": extended.PeakJobMemoryUsed / 1e6,
    }


def run_unix(command):
    import resource

    start = time.monotonic()
    status = subprocess.run(command).returncode
    wall = time.monotonic() - start
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    scale = 1 if sys.platform == "darwin" else 1024
    return {
        "status": status,
        "wall_s": wall,
        "user_s": usage.ru_utime,
        "kernel_s": usage.ru_stime,
        "processes": None,
        "peak_job_mb": usage.ru_maxrss * scale / 1e6,
    }


def main():
    args = sys.argv[1:]
    label = ""
    if args[:1] == ["--label"]:
        label, args = args[1], args[2:]
    if args[:1] == ["--"]:
        args = args[1:]
    if not args:
        sys.exit("usage: cpu-time.py [--label NAME] -- command args...")
    result = (run_windows if os.name == "nt" else run_unix)(args)
    result["cpu_s"] = result["user_s"] + result["kernel_s"]
    result["label"] = label
    result["command"] = " ".join(args)
    line = json.dumps(result)
    print("cpu-time: " + line, file=sys.stderr)
    log = os.environ.get("KELVIN_CPU_LOG")
    if log:
        with open(log, "a") as handle:
            handle.write(line + "\n")
    sys.exit(result["status"])


main()
