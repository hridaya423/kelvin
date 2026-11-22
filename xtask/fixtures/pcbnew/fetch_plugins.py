"""The one fetch of the five plugin zips (rule 30 g).

    python fetch_plugins.py            check the zips in the fixture folder against plugins.txt (no network)
    python fetch_plugins.py --fetch    download each missing zip from its pinned address, check its sha256, extract it

The fixture folder is KELVIN_PLUGIN_FIXTURES (default D:/kelvin/plugin-fixtures). No gate calls this script with --fetch.
"""

import hashlib
import os
import sys
import urllib.request
import zipfile

LIST = os.path.join(os.path.dirname(os.path.abspath(__file__)), "plugins.txt")
FOLDER = os.environ.get("KELVIN_PLUGIN_FIXTURES", "D:/kelvin/plugin-fixtures")


def entries():
    with open(LIST, encoding="utf-8") as handle:
        for line in handle:
            line = line.strip()
            if line and not line.startswith("#"):
                identifier, version, licence, address, sha256 = line.split()
                yield identifier, version, licence, address, sha256


def digest(path):
    hasher = hashlib.sha256()
    with open(path, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            hasher.update(block)
    return hasher.hexdigest()


def main():
    fetch = "--fetch" in sys.argv[1:]
    failed = 0
    os.makedirs(FOLDER, exist_ok=True)
    for identifier, version, licence, address, sha256 in entries():
        zip_path = os.path.join(FOLDER, f"{identifier}-{version}.zip")
        extracted = os.path.join(FOLDER, f"x-{identifier}-{version}")
        if not os.path.isfile(zip_path):
            if not fetch:
                print(f"missing {zip_path}")
                failed += 1
                continue
            with urllib.request.urlopen(address) as response, open(zip_path, "wb") as target:
                target.write(response.read())
        actual = digest(zip_path)
        if actual != sha256:
            print(f"wrong sha256 {zip_path}: {actual}, expected {sha256}")
            failed += 1
            continue
        if not os.path.isdir(extracted):
            if not fetch:
                print(f"not extracted {extracted}")
                failed += 1
                continue
            with zipfile.ZipFile(zip_path) as archive:
                archive.extractall(extracted)
        print(f"ok {identifier} {version} {licence} {actual}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
