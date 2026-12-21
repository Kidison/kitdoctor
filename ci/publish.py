"""Generate the Pages site and archive a release from the same checked packages."""
import http.client
import json
import os
from pathlib import Path
import re
from shutil import copyfile
import sys
from urllib.parse import urlsplit

from package import BUILD, NAMES, PACKAGES, VERSION, hashes, require, validate

FILES = (*NAMES, "SHA256SUMS")
IMAGES = ("kit.png", "review.png", "compare.png")
TAG = f"v{VERSION}-build.{BUILD}"


def site():
    project = os.environ["CI_PROJECT_URL"]
    commit = os.environ["CI_COMMIT_SHA"]
    pipeline = os.environ["CI_PIPELINE_ID"]
    require(re.fullmatch(r"https://gitlab\.com/(?:[\w.-]+/)+[\w.-]+", project), "Invalid project URL")
    require(re.fullmatch("[a-f0-9]{40}", commit) and pipeline.isdecimal(), "Invalid build reference")
    require(re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", VERSION) and BUILD.isdecimal(), "Invalid release label")
    out = Path("public")
    out.mkdir()
    for name in FILES:
        copyfile(PACKAGES / name, out / name)
    for name in IMAGES:
        src = Path("pages") / name
        require(not src.is_symlink() and src.read_bytes()[:8] == b"\x89PNG\r\n\x1a\n", name)
        copyfile(src, out / name)
    html = Path("pages/index.html").read_text(encoding="utf8")
    for name in FILES:
        require(f'href="{name}"' in html, "Missing link " + name)
    for label, value in (("VERSION", VERSION), ("BUILD", BUILD), ("REPO", project),
                         ("COMMIT", commit), ("PIPELINE", pipeline)):
        marker = f"@{label}@"
        require(marker in html, "Missing site marker " + marker)
        html = html.replace(marker, value)
    (out / "index.html").write_text(html, encoding="utf8")


def release():
    site()
    project = os.environ["CI_API_V4_URL"] + "/projects/" + os.environ["CI_PROJECT_ID"]
    api = urlsplit(project)
    require(api.scheme == "https" and api.hostname == "gitlab.com", "Expected GitLab.com")

    def call(method, suffix, body=None):
        headers = {"JOB-TOKEN": os.environ["CI_JOB_TOKEN"]}
        if isinstance(body, dict):
            headers["Content-Type"] = "application/json"
            body = json.dumps(body).encode()
        conn = http.client.HTTPSConnection(api.hostname, timeout=90)
        try:
            conn.request(method, api.path + suffix, body, headers)
            response = conn.getresponse()
            data = response.read()
            if response.status == 404 and method == "GET":
                return None
            if response.status not in (200, 201):
                raise RuntimeError(f"{method} {suffix} failed ({response.status})")
            return json.loads(data) if data and method == "GET" else True
        finally:
            conn.close()

    if call("GET", "/releases/" + TAG):
        print(TAG, "already published")
        return
    prefix = "/packages/generic/kitdoctor/" + VERSION + "-" + BUILD + "/"
    links = []
    for name in ("index.html", *IMAGES):
        call("PUT", prefix + name, (Path("public") / name).read_bytes())
    for name in FILES:
        call("PUT", prefix + name, (PACKAGES / name).read_bytes())
        links.append(dict(name=name, url=project+prefix+name, link_type="package"))
    call("POST", "/releases", dict(
        tag_name=TAG, ref=os.environ["CI_COMMIT_SHA"], name=f"KitDoctor {VERSION} · Build {BUILD}",
        description="Windows x64, universal macOS, Linux x64 and corresponding GPLv3 source. "
                    "[Latest downloads](https://kitdoctor.gitlab.io/)\n\n"
                    "The Mac app uses an ad hoc signature and is not notarized.\n\n"
                    "SHA-256\n\n```\n" + hashes() + "```",
        assets=dict(links=links)))
    print("Published", TAG)


if __name__ == "__main__":
    for filename in NAMES:
        validate(filename)
    require((PACKAGES / "SHA256SUMS").read_bytes() == hashes().encode(), "Release hash mismatch")
    {"site": site, "release": release}[sys.argv[1]]()
