"""Publish the approved upstream release without executing upstream code."""
import hashlib
import json
from pathlib import Path
import re
from time import sleep
from urllib.error import HTTPError, URLError
from urllib.request import urlopen

API = "https://gitlab.com/api/v4/projects/90575967"
BUNDLES = {"KitDoctor-windows.zip", "KitDoctor-linux.tar.gz", "KitDoctor-macos.zip", "KitDoctor-source.zip"}


def get(path):
    for attempt in range(4):
        try:
            with urlopen(API + path, timeout=90) as response:
                return response.read()
        except (HTTPError, URLError, TimeoutError):
            if attempt == 3:
                raise
            sleep(2 ** attempt)


def deploy():
    release = json.loads(get("/releases/permalink/latest"))
    sha = release["commit"]["id"]
    tag = re.fullmatch(r"v(\d+\.\d+\.\d+)-build\.(\d+)", release["tag_name"])
    if not tag or not re.fullmatch("[0-9a-f]{40}", sha):
        raise ValueError("Invalid release identity")
    version, build = tag.groups()
    path = f"/packages/generic/kitdoctor/{version}-{build}/"
    out = Path("public")
    out.mkdir()
    sums = get(path + "SHA256SUMS")
    entries = re.findall(r"^([a-f0-9]{64})  ([\w.-]+)$", sums.decode("ascii"), re.M)
    if len(entries) != len(BUNDLES) or {name for _, name in entries} != BUNDLES:
        raise ValueError("Unexpected file list")
    if sums != "".join(f"{digest}  {name}\n" for digest, name in entries).encode():
        raise ValueError("Unexpected checksum data")
    (out / "SHA256SUMS").write_bytes(sums)
    for digest, name in entries:
        data = get(path + name)
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError("Download mismatch for " + name)
        (out / name).write_bytes(data)
    for name in ("kit.png", "compare.png", "review.png"):
        image = get(path + name)
        if not image.startswith(b"\x89PNG\r\n\x1a\n"):
            raise ValueError("Invalid image")
        (out / name).write_bytes(image)
    html = get(path + "index.html")
    if f"https://gitlab.com/kitdoctor/kitdoctor/-/tree/{sha}".encode() not in html:
        raise ValueError("Page does not link to the released source")
    (out / "index.html").write_bytes(html)
    if json.loads(get("/repository/branches/main"))["commit"]["id"] != sha:
        raise ValueError("A newer commit has superseded this release")
    print("Verified KitDoctor", version, "build", build, sha)


if __name__ == "__main__":
    deploy()
