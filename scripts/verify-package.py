"""Inspect extracted/installed packages; run with the host platform's Python 3."""

import os
from pathlib import Path
import re
import subprocess
import sys


def run(*args):
    return subprocess.check_output(args, text=True, stderr=subprocess.STDOUT, timeout=60)


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def inspect(binary, helper=False, appimage_root=None):
    print(f"Inspecting {binary}", flush=True)
    if sys.platform == "darwin":
        # Media libraries are static; only Apple system libraries/frameworks are allowed.
        dependencies = run("otool", "-L", str(binary)).splitlines()[1:]
        for line in dependencies:
            dependency = line.strip().split(" (", 1)[0]
            require(dependency.startswith(("/usr/lib/", "/System/Library/")),
                    f"Unbundled dependency in {binary}: {dependency}")
        run("codesign", "--verify", "--strict", str(binary))
    elif sys.platform == "win32":
        dependencies = re.findall(r"^\s+([\w.-]+\.dll)\s*$",
                                  run("dumpbin", "/dependents", str(binary)), re.MULTILINE | re.IGNORECASE)
        require(dependencies, f"Could not inspect PE imports: {binary}")
        for dependency in dependencies:
            name = dependency.lower()
            require(not name.startswith(("vcruntime", "msvcp", "concrt", "libheif", "heif",
                                         "libde265", "de265", "x265", "avcodec", "avformat", "avutil",
                                         "avfilter", "swscale", "swresample")),
                    f"Unexpected runtime DLL in {binary}: {dependency}")
            require(name.startswith(("api-ms-", "ext-ms-"))
                    or (Path(os.environ["SystemRoot"]) / "System32" / dependency).is_file(),
                    f"Non-system DLL in {binary}: {dependency}")
    else:
        metadata = run("readelf", "-d", str(binary))
        dependencies = re.findall(r"\(NEEDED\).*\[(.*?)\]", metadata)
        for dependency in dependencies:
            require(not re.search(r"(heif|de265|x265|avcodec|avformat|avutil|avfilter|swscale|swresample)", dependency),
                    f"Media dependency must be static in {binary}: {dependency}")
            if helper:
                require(re.fullmatch(r"(?:lib(?:c|m|mvec|pthread|dl|rt|stdc\+\+|gcc_s|z)\.so(?:\.[0-9]+)*|ld-linux[^/]*)", dependency),
                        f"Unexpected helper dependency in {binary}: {dependency}")
            elif appimage_root is not None:
                # libmvec is glibc's vector math library and stays with the host libc.
                baseline = re.fullmatch(r"(?:lib(?:c|m|mvec|pthread|dl|rt|stdc\+\+|gcc_s|resolv|util)\.so(?:\.[0-9]+)*|ld-linux[^/]*)", dependency)
                require(baseline or any(appimage_root.rglob(dependency)),
                        f"AppImage is missing a direct application dependency: {dependency}")
        require(not re.search(r"(?:RPATH|RUNPATH).*\[.*(?:vcpkg|/home/runner|/Users/runner)", metadata),
                f"Build-machine search path in {binary}")


def main():
    root = Path(sys.argv[1]).resolve()
    require(root.is_dir(), f"Missing installed package: {root}")
    suffix = ".exe" if sys.platform == "win32" else ""
    # Discover files inside the installed package, never source-tree fallbacks.
    for tool in ("ffmpeg", "ffprobe"):
        matches = list(root.rglob(f"bin/{tool}{suffix}"))
        require(len(matches) == 1, f"Expected one bundled {tool}, found {matches}")
        binary = matches[0]
        require(os.access(binary, os.X_OK), f"Resource is not executable: {binary}")
        inspect(binary, helper=True)
        # A neutral cwd prevents accidental source-tree resource resolution.
        subprocess.run([str(binary), "-version"], cwd=root, check=True, timeout=30,
                       stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)

    applications = [p for p in root.rglob("*")
                    if p.is_file() and p.name.lower() == f"heic-nope{suffix}"]
    require(len(applications) == 1, f"Expected one application executable, found {applications}")
    inspect(applications[0], appimage_root=root if root.name == "squashfs-root" else None)
    if sys.platform == "darwin":
        run("codesign", "--verify", "--deep", "--strict", str(root))
    print("Package resources and native dependencies verified.")


if __name__ == "__main__":
    main()
