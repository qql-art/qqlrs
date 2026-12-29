"""Build one native CLI archive from the root of a clean checkout."""

import json
import os
from pathlib import Path
import subprocess
from zipfile import ZipFile, ZipInfo

RUST = Path("release/rust-version").read_text().strip()


def output(*cmd):
    return subprocess.check_output(cmd, text=True).strip()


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
             "--remap-path-prefix=" + str(Path.home() / ".cargo") + "=/cargo"]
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
    with ZipFile(archive, "x") as z:
        for path in [binary, Path("README.md"), *sorted(Path(".").glob("LICENSE-*"))]:
            entry = ZipInfo(path.name)
            entry.create_system = 3
            entry.external_attr = (0o100755 if path == binary else 0o100644) << 16
            data = path.read_bytes()
            if path != binary:
                data = data.replace(b"\r\n", b"\n")
            z.writestr(entry, data)
    print(archive)


if __name__ == "__main__":
    main()
