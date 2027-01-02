"""Package native x64 and ARM64 CI builds and sign its manifest without running the downloaded EXE."""
import hashlib
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

def run(*args, **kw):
    return subprocess.run(args, check=True, **kw)

def main():
    assets = Path(sys.argv[1]).resolve()
    version = os.environ['VERSION']
    if not re.fullmatch(r'v\d+\.\d+\.\d+', version):
        raise ValueError('Invalid release version')
    root = Path(__file__).resolve().parents[1]
    expected_version = re.search(r'^version = "([^"]+)"', (root / 'Cargo.toml').read_text(), re.M)[1]
    if version != f'v{expected_version}':
        raise ValueError('Version mismatch')
    seed = bytes.fromhex(os.environ.pop('SIGNING_SEED', ''))
    if len(seed) != 32:
        raise ValueError('Missing or malformed signing secret')
    manifests = []
    for arch, asset_name, suffix, machine in (
        ("x64", "WinRust.exe", "", b"\x64\x86"),
        ("arm64", "WinRust-arm64.exe", "-arm64", b"\x64\xaa"),
    ):
        exe = assets / asset_name
        (assets / arch / "plugin-launcher.exe").rename(exe)
        with exe.open("rb") as f:
            if f.read(2) != b"MZ":
                raise ValueError("Not a PE executable")
            f.seek(0x3c)
            f.seek(int.from_bytes(f.read(4), "little"))
            if f.read(6) != b"PE\x00\x00" + machine:
                raise ValueError(f"Incorrect PE architecture for {arch}")
        manifest = assets / f"manifest{suffix}.txt"
        with exe.open("rb") as f:
            digest = hashlib.file_digest(f, "sha256").hexdigest()
        manifest.write_bytes(f"winrust-manifest 1\nversion {version}\n{digest} {asset_name}\n".encode())
        manifests.append((manifest, assets / f"manifest{suffix}.sig"))
    with tempfile.TemporaryDirectory() as td:
        temp = Path(td)
        key = temp / 'secret.der'
        # RFC 8410 PKCS#8 wrapping of a raw 32-byte Ed25519 seed.
        fd = os.open(key, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'wb') as f:
            f.write(bytes.fromhex('302e020100300506032b657004220420') + seed)
        pub = temp / 'public.der'
        run('openssl', 'pkey', '-inform', 'DER', '-in', str(key), '-pubout', '-outform', 'DER', '-out', str(pub))
        expected = bytes.fromhex('302a300506032b6570032100' + (root / 'update-key.pub').read_text().strip())
        if pub.read_bytes() != expected:
            raise ValueError('Signing secret does not match embedded fork public key')
        for manifest, destination in manifests:
            sig = temp / 'manifest.sig.bin'
            run('openssl', 'pkeyutl', '-sign', '-rawin', '-keyform', 'DER', '-inkey', str(key), '-in', str(manifest), '-out', str(sig))
            run('openssl', 'pkeyutl', '-verify', '-rawin', '-pubin', '-keyform', 'DER', '-inkey', str(pub), '-in', str(manifest), '-sigfile', str(sig))
            destination.write_text(sig.read_bytes().hex() + '\n', encoding='ascii')
    print(f'Prepared {version}: x64 and ARM64 installers and verified signed manifests')

if __name__ == '__main__':
    main()
