# KitDoctor release guide

The [source project](https://gitlab.com/kitdoctor/kitdoctor) builds the app and renders the [download page](https://kitdoctor.gitlab.io/). Edit the template in this folder. The version and build number come from Cargo.toml and CI_PIPELINE_IID.

Each main pipeline builds Windows x64 with MinGW, Linux x64 with ALSA and X11/Wayland, and both Intel and Apple silicon Mac binaries on Linux runners. The Mac builds link against open-source cross-sysroot definitions and the system framework imports in `ci/macos_links.py`. They use a 12.0 deployment target. The packaging job combines both architectures into one app and uses rcodesign for ad hoc signing. The Windows binary is unsigned. Mac notarization and Apple Developer ID signing are not configured.

The Linux job runs tests plus the real app with `--smoke-test` under Xvfb. The package job checks the PE, ELF, both Mach-O slices, ad hoc code hashes, file permissions, archive contents and sample files. Mac builds need a Mac to verify runtime behavior. The same smoke test is included on all three platforms.

## Publishing

The release job verifies that the commit is still at the tip of protected `main`. It compares the source ZIP with `ci/source.txt` and the checkout, checks the four SHA-256 sums, and publishes a versioned package and GitLab release. Each tag has the form `v1.4.0-build.1`. The download page links back to the exact source revision and pipeline.

The final job triggers the existing Pages project using GitLab's built-in downstream pipeline support. The Pages project uses its own reviewed copies of [ci/pages.yml](../ci/pages.yml) and [ci/deploy.py](../ci/deploy.py). It downloads the public release, verifies the checksums and source revision, and serves only four archives, SHA256SUMS, index.html and three screenshots. No private repository checkout, Git metadata, build logs or account details are copied to the site. The site has no analytics or download counter.

Only maintainers can push or merge to upstream `main` or create release tags. Merge request pipelines run the Linux job without deployment. Before accepting a contribution, review all changes, especially dependency updates, release scripts and pipeline definitions.

## Maintaining a release

Update Cargo.toml and Cargo.lock together. Review and add new paths to `ci/source.txt` before committing. Keep the Pages project's copies of the deployment files in sync when you change publishing. To roll back a change, revert it on main and let the next pipeline rebuild. For a local Windows package, run `package.ps1` after building the release.

For dependency changes, install cargo-about 0.9.3, run `cargo fetch --locked` and generate notices with `cargo about generate --frozen -c ci/about.toml -o THIRD_PARTY.txt ci/about.hbs`. Append the font license files from the locked epaint_default_fonts crate's fonts directory. Review the licenses and include the updated notices in the commit.
