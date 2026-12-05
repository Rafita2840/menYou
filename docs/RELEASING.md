# Releasing

MenYou ships as a zip on GitHub Releases and on winget as `Rafita2840.MenYou` (a portable package: winget unpacks the zip and puts `menyou` on the PATH).

## Make a release

1. In a pull request, set `version` in the root `Cargo.toml` to the new version and move the `[Unreleased]` notes in `CHANGELOG.md` under it. Merge it.
2. Tag the merge commit and push the tag:

   ```powershell
   git checkout main; git pull
   git tag v0.2.0
   git push origin v0.2.0
   ```

3. `.github/workflows/release.yml` checks that the tag matches `Cargo.toml`, runs the tests, builds, and makes a **draft** release with:
   - `menyou-<version>-x64.zip` (`menyou.exe`, `menyou-settings.exe`, `menyou_trayhook.dll`, the license and the README) and its `.sha256`;
   - `winget-manifests-<version>.zip`: the manifests in `packaging/winget/` with the version, URL and hash filled in.
4. Check the draft and publish it. winget can only download from a published release.

## Test the winget package

On a PC (or Windows Sandbox) without MenYou, after publishing the release:

```powershell
Expand-Archive winget-manifests-0.2.0.zip manifests
winget settings --enable LocalManifestFiles   # once, as administrator
winget install --manifest manifests
menyou
```

## Send it to winget

winget's catalogue lives in [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs); each version is a pull request there.

- **First version:** fork `microsoft/winget-pkgs`, copy the three filled-in manifests to `manifests/r/Rafita2840/MenYou/<version>/`, and open a pull request. Or let [wingetcreate](https://github.com/microsoft/winget-create) do it: `wingetcreate submit manifests`.
- **Later versions:** `wingetcreate update Rafita2840.MenYou --version <version> --urls <zip URL> --submit`.

Microsoft's bots validate the package, and a moderator merges it, usually within a few days.

## Uninstall

A portable package has no uninstaller of its own, so quit MenYou before removing it; quitting brings Explorer's taskbar back (D2):

```powershell
menyou --quit
winget uninstall Rafita2840.MenYou
```

If the taskbar is ever still hidden, `menyou --restore-taskbar` or restarting "Windows Explorer" in Task Manager brings it back.
