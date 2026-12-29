"""Build one native CLI archive from the root of a clean checkout."""

import json
import os
from pathlib import Path
import subprocess
from zipfile import ZipFile, ZipInfo

RUST = Path("release/rust-version").read_text().strip()


def output(*cmd):
    return subprocess.check_output(cmd, encoding="utf-8").strip()


def notices(cargo, host):
    """Collect the license texts shipped in the locked crates for this target."""
    metadata = json.loads(output(*cargo, "metadata", "--frozen", "--format-version", "1",
                                 "--filter-platform", host))
    for pkg in sorted(metadata["packages"], key=lambda p: (p["name"], p["version"])):
        if not pkg["source"]:
            continue
        yield f'{pkg["name"]} {pkg["version"]} ({pkg["license"]})'
        root = Path(pkg["manifest_path"]).parent
        texts = sorted([*root.glob("LICENSE*"), *root.glob("NOTICE*")])
        if not texts:
            if pkg["name"] == "sw-composite":
                texts = [Path("release/sw-composite.txt")]
            elif "Apache-2.0" in pkg["license"]:
                yield "See LICENSE-APACHE."
            else:
                raise ValueError(f'Missing license text for {pkg["name"]}')
        for path in texts:
            if path.is_file():
                yield path.read_text(encoding="utf-8")


def main():
    rust = "+" + RUST
    compiler = output("rustc", rust, "-vV")
    print(compiler, flush=True)
    host = next(s.split()[1] for s in compiler.splitlines() if s.startswith("host: "))
    expected = os.getenv("EXPECTED_HOST", host)
    if host != expected:
        raise SystemExit(f"Expected {expected}, got {host}")

    cargo = ["cargo", rust]
    metadata = json.loads(output(*cargo, "metadata", "--locked", "--no-deps",
                                 "--format-version", "1"))
    package, = metadata["packages"]
    tag = "v" + package["version"]
    if os.getenv("GITHUB_REF_TYPE") == "tag" and os.environ["GITHUB_REF_NAME"] != tag:
        raise SystemExit(f"Tag must match {tag}")

    flags = ["--remap-path-prefix=" + str(Path.cwd()) + "=/src",
             "--remap-path-prefix=" + str(os.getenv("CARGO_HOME", Path.home() / ".cargo")) + "=/cargo"]
    if host.endswith("-msvc"):
        flags.append("-Clink-arg=/Brepro")
    env = dict(os.environ, CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags),
               CARGO_PROFILE_RELEASE_DEBUG="false", CARGO_PROFILE_RELEASE_STRIP="symbols",
               CARGO_INCREMENTAL="0", SOURCE_DATE_EPOCH=output("git", "log", "-1", "--format=%ct"))
    subprocess.run([*cargo, "fetch", "--locked", "--target", host], check=True, env=env)
    subprocess.run([*cargo, "build", "--frozen", "--release", "--target", host,
                    "--bin", "qql-cli"], check=True, env=env)
    binary = Path(metadata["target_directory"]) / host / "release" / (
        "qql-cli.exe" if host.endswith("-msvc") else "qql-cli")
    archive = Path("dist") / f"qql-cli-{tag}-{host}.zip"
    archive.parent.mkdir(exist_ok=True)
    # Stored entries avoid compressor differences. Fix mtimes, order and modes.
    def write_entry(z, name, data, mode=0o100644):
        entry = ZipInfo(name)
        entry.create_system = 3
        entry.external_attr = mode << 16
        z.writestr(entry, data)

    licenses = "\n\n".join(notices(cargo, host))
    with ZipFile(archive, "x") as z:
        write_entry(z, binary.name, binary.read_bytes(), 0o100755)
        for path in [Path("README.md"), *sorted(Path(".").glob("LICENSE-*"))]:
            write_entry(z, path.name, path.read_text(encoding="utf-8"))
        write_entry(z, "release/README.md", Path("release/README.md").read_text(encoding="utf-8"))
        write_entry(z, "THIRD-PARTY-NOTICES.txt", licenses)
    print(archive)


if __name__ == "__main__":
    main()
