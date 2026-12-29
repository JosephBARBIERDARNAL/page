"""Build for the native host. Run from gui/ with Python 3.11 or newer."""

import json
import plistlib
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path


def run(*args):
    subprocess.run(args, check=True)


def output(*args):
    return subprocess.check_output(args, encoding="utf-8").strip()


def notices(host, destination):
    metadata = json.loads(output("cargo", "metadata", "--locked", "--format-version", "1",
                                 "--filter-platform", host))
    active = set(output("cargo", "tree", "--locked", "-e", "normal", "--prefix", "none",
                        "--format", "{p}").splitlines())
    active = {tuple(line.split()[:2]) for line in active}
    files = [Path("../LICENSE"), Path("../LICENSE-APACHE"),
             Path("../crates/page_validation/THIRD_PARTY_NOTICES.md"),
             *Path("fonts").glob("LICENSE*")]
    lines = ["page desktop", "The following Rust crates are used unmodified.",
             "Source archives for each version are available at the URLs below."]
    for pkg in metadata["packages"]:
        name, version = pkg["name"], pkg["version"]
        if not pkg["source"] or (name, f"v{version}") not in active:
            continue
        lines.append(f"{name} {version} · {pkg['license']}\n"
                     f"https://crates.io/api/v1/crates/{name}/{version}/download")
        root = Path(pkg["manifest_path"]).parent
        for directory in [root, root / "assets", root / "LICENSES"]:
            if directory.is_dir():
                files.extend(p for p in sorted(directory.iterdir()) if p.is_file()
                             and any(tag in p.name.upper() for tag in
                                     ("LICENSE", "LICENCE", "NOTICE", "COPYING", "COPYRIGHT")))
    seen = set()
    for path in files:
        text = path.read_text(encoding="utf-8", errors="replace").strip()
        if text and text not in seen:
            lines.append(f"{path.parent.name}/{path.name}\n{text}")
            seen.add(text)
    destination.write_text("\n\n".join(lines), encoding="utf-8")


def macos(root, output_dir, version, host):
    bundle = root / "image/page.app/Contents"
    resources = bundle / "Resources"
    resources.mkdir(parents=True)
    (bundle / "MacOS").mkdir()
    shutil.copy2("target/release/page-desktop", bundle / "MacOS")
    notices(host, resources / "ThirdPartyNotices.txt")
    icons = root / "page.iconset"
    icons.mkdir()
    for size in (16, 32, 128, 256, 512):
        for factor, suffix in [(1, ""), (2, "@2x")]:
            run("rsvg-convert", "-w", str(size * factor), "-o",
                icons / f"icon_{size}x{size}{suffix}.png", "../docs/images/logo-on-light.svg")
    run("iconutil", "-c", "icns", icons, "-o", resources / "page.icns")
    info = dict(CFBundleIdentifier="io.github.josephbarbierdarnal.page",
                CFBundleExecutable="page-desktop", CFBundleName="page",
                CFBundlePackageType="APPL", CFBundleIconFile="page.icns",
                CFBundleVersion=version, CFBundleShortVersionString=version,
                NSHighResolutionCapable=True, CFBundleDocumentTypes=[
                    dict(CFBundleTypeName="PDF", LSItemContentTypes=["com.adobe.pdf"],
                         CFBundleTypeRole="Viewer", LSHandlerRank="Alternate")])
    (bundle / "Info.plist").write_bytes(plistlib.dumps(info))
    run("codesign", "--force", "--sign", "-", bundle.parent)
    run("codesign", "--verify", "--strict", bundle.parent)
    (root / "image/Applications").symlink_to("/Applications")
    dmg = output_dir / f"page-{version}-{host}.dmg"
    run("hdiutil", "create", "-ov", "-format", "UDZO", "-volname", "page",
        "-srcfolder", root / "image", dmg)
    run("hdiutil", "verify", dmg)


def linux(root, output_dir, version, host):
    arch = output("dpkg", "--print-architecture")
    for folder in ["DEBIAN", "usr/bin", "usr/share/applications",
                   "usr/share/icons/hicolor/scalable/apps", "usr/share/doc/page-desktop"]:
        (root / folder).mkdir(parents=True, exist_ok=True)
    shutil.copy2("target/release/page-desktop", root / "usr/bin")
    shutil.copy2("../docs/images/logo-on-light.svg",
                 root / "usr/share/icons/hicolor/scalable/apps/page-desktop.svg")
    notices(host, root / "usr/share/doc/page-desktop/copyright")
    (root / "usr/share/applications/page-desktop.desktop").write_text("""[Desktop Entry]
Type=Application
Name=page
Comment=Check PDF accessibility and archival conformance
Exec=page-desktop %F
Icon=page-desktop
MimeType=application/pdf;
Categories=Office;Accessibility;
Terminal=false
""")
    (root / "DEBIAN/control").write_text(f"""Package: page-desktop
Version: {version}
Architecture: {arch}
Maintainer: page contributors <noreply@github.com>
Depends: libc6, libgcc-s1, libfontconfig1, libxkbcommon-x11-0, libxcb1, libvulkan1, xdg-utils, xdg-desktop-portal
Description: Offline PDF accessibility and archival conformance checker
""")
    package = output_dir / f"page-{version}-{arch}.deb"
    run("dpkg-deb", "--root-owner-group", "--build", root, package)
    run("dpkg-deb", "--info", package)


def windows(root, output_dir, version, host):
    notices(host, root / "ThirdPartyNotices.txt")
    compiler = shutil.which("iscc") or r"C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
    run(compiler, f"/DVersion={version}", f"/DNotices={root / 'ThirdPartyNotices.txt'}",
        f"/O{output_dir}", "packaging/windows.iss")


if __name__ == "__main__":
    version = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
    if version != tomllib.loads(Path("../Cargo.toml").read_text())["workspace"]["package"]["version"]:
        sys.exit("Desktop and engine versions must match")
    host = output("rustc", "-vV").split("host: ")[1].splitlines()[0]
    destination = Path("target/packages").resolve()
    destination.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory() as temp:
        builder = {"darwin": macos, "win32": windows, "linux": linux}[sys.platform]
        builder(Path(temp), destination, version, host)
