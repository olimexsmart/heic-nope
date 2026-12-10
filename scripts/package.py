"""Build a portable archive from an already compiled native application."""

import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import zipfile


ROOT = Path(__file__).resolve().parent.parent


def main():
    target = sys.argv[1]
    supported = {
        "x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu",
        "aarch64-apple-darwin", "x86_64-apple-darwin",
    }
    if target not in supported:
        raise SystemExit(f"Unsupported target: {target}")
    windows = "windows" in target
    macos = "darwin" in target
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
    filename = f"HEIC-Nope_{version}_{target}"
    suffix = ".exe" if windows else ""
    dist = ROOT / "dist"
    dist.mkdir(exist_ok=True)
    binary = ROOT / "target" / target / "release" / f"HEIC-Nope{suffix}"
    with tempfile.TemporaryDirectory(prefix="package-", dir=dist) as temporary:
        stage = Path(temporary)
        package = stage / ("HEIC-Nope.app" if macos else "HEIC-Nope")
        executable_dir = package / "Contents/MacOS" if macos else package
        resource_dir = package / "Contents/Resources" if macos else package
        executable_dir.mkdir(parents=True)
        (resource_dir / "bin").mkdir(parents=True)
        shutil.copy2(binary, executable_dir / binary.name)
        for tool in ("ffmpeg", "ffprobe"):
            destination = resource_dir / "bin" / f"{tool}{suffix}"
            shutil.copy2(ROOT / "bin" / destination.name, destination)
            destination.chmod(0o755)
        (executable_dir / binary.name).chmod(0o755)
        if macos:
            shutil.copy2(ROOT / "assets/icons/icon.icns", resource_dir / "icon.icns")
            with (package / "Contents/Info.plist").open("wb") as output:
                plistlib.dump({
                    "CFBundleExecutable": "HEIC-Nope", "CFBundleName": "HEIC-Nope",
                    "CFBundleDisplayName": "HEIC-Nope", "CFBundleIdentifier": "com.gliol.HEIC-Nope",
                    "CFBundlePackageType": "APPL", "CFBundleIconFile": "icon.icns",
                    "CFBundleVersion": version, "CFBundleShortVersionString": version,
                    "NSHighResolutionCapable": True,
                }, output)
            identity = os.environ.get("APPLE_SIGNING_IDENTITY", "-")
            for executable in [*sorted((resource_dir / "bin").iterdir()), executable_dir / binary.name, package]:
                subprocess.run(["codesign", "--force", "--sign", identity, str(executable)], check=True)
        else:
            shutil.copy2(ROOT / "README.md", package / "README.md")
        subprocess.run([sys.executable, str(ROOT / "scripts/verify-package.py"), str(package)], check=True)
        if "linux" in target:
            archive = dist / f"{filename}.tar.gz"
            with tarfile.open(archive, "w:gz") as output:
                output.add(package, arcname=package.name)
        else:
            archive = dist / f"{filename}.zip"
            with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as output:
                for path in sorted(package.rglob("*")):
                    output.write(path, path.relative_to(stage))
        print(f"Created {archive}")


if __name__ == "__main__":
    main()
