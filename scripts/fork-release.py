"""Package an x64 CI build and sign its manifest without running the downloaded EXE."""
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
    exe = assets / 'WinRust.exe'
    (assets / 'plugin-launcher.exe').rename(exe)
    if exe.stat().st_size == 0:
        raise ValueError('Empty installer')
    # Verify PE machine type before signing (only native x64 releases are supported).
    with exe.open('rb') as f:
        if f.read(2) != b'MZ':
            raise ValueError('Not a PE executable')
        f.seek(0x3c)
        f.seek(int.from_bytes(f.read(4), 'little'))
        if f.read(6) != b'PE\x00\x00\x64\x86':
            raise ValueError('Installer is not x64')
    manifest = assets / 'manifest.txt'
    manifest.write_bytes(f'winrust-manifest 1\nversion {version}\n{hashlib.file_digest(exe.open("rb"), "sha256").hexdigest()} WinRust.exe\n'.encode())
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
        sig = temp / 'manifest.sig.bin'
        run('openssl', 'pkeyutl', '-sign', '-rawin', '-keyform', 'DER', '-inkey', str(key), '-in', str(manifest), '-out', str(sig))
        run('openssl', 'pkeyutl', '-verify', '-rawin', '-pubin', '-keyform', 'DER', '-inkey', str(pub), '-in', str(manifest), '-sigfile', str(sig))
        (assets / 'manifest.sig').write_text(sig.read_bytes().hex() + '\n', encoding='ascii')
    print(f'Prepared {version}: x64 installer and verified signed manifest')

if __name__ == '__main__':
    main()
