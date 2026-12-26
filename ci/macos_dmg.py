"""Build a compressed disk image and compare its read-only contents with the app ZIP."""

from contextlib import contextmanager, suppress
import os
from pathlib import Path
import stat
import subprocess
import tempfile

from macos_signature import verified_identity
from release_tools import check_disk_image, sha256


APP = "OneTagger.app"
HDIUTIL = "/usr/bin/hdiutil"


def run(*args):
    subprocess.run(args, check=True, timeout=180)


def create_image(app, image):
    # Never modify or re-sign the app while packaging it. Give the volume
    # root normal permissions while the outer scratch directory stays private.
    with tempfile.TemporaryDirectory(prefix="OneTagger image ") as root:
        source = Path(root) / "volume"
        source.mkdir(mode=0o755)
        run("/usr/bin/ditto", app, source / APP)
        (source / "Applications").symlink_to("/Applications", target_is_directory=True)
        run(HDIUTIL, "create", "-srcfolder", source, "-volname", "OneTagger",
            "-fs", "HFS+", "-format", "UDZO", image)


@contextmanager
def mounted_read_only(image):
    # Never recursively remove a mount point, even if a detach fails.
    mount = Path(tempfile.mkdtemp(prefix="OneTagger volume ")).resolve()
    try:
        run(HDIUTIL, "attach", "-readonly", "-nobrowse", "-noautoopen", "-mountpoint", mount, image)
        if not mount.is_mount() or not os.statvfs(mount).f_flag & os.ST_RDONLY:
            raise ValueError("Expected a mounted read-only OneTagger volume")
        yield mount
    finally:
        # Also handle an attach that timed out after mounting the volume.
        if mount.is_mount():
            try:
                run(HDIUTIL, "detach", mount)
            except (subprocess.CalledProcessError, subprocess.TimeoutExpired):
                run(HDIUTIL, "detach", "-force", mount)
        with suppress(FileNotFoundError):  # hdiutil may have removed the empty directory.
            mount.rmdir()


def bundle_contents(app):
    if app.is_symlink() or not app.is_dir():
        raise ValueError("Expected an app directory")
    result = {}
    for entry in app.rglob("*"):
        mode = entry.lstat().st_mode
        if not (stat.S_ISDIR(mode) or stat.S_ISREG(mode)):
            raise ValueError("Unexpected app bundle link or special file")
        result[entry.relative_to(app)] = (mode & 0o111, sha256(entry) if stat.S_ISREG(mode) else None)
    return result


def verify_image(image, extracted_app, *, app_zip=None, signing=None):
    """Run on fresh, unprivileged Macs. Unsigned mode rehearses the layout in Build."""
    team = signing["team_id"] if signing is not None else None
    if signing is not None:
        check_disk_image(image, app_zip, signing)
        if verified_identity(image, team) != signing["disk_image"]["identity"]:
            raise ValueError("Disk image identity differs from the signed manifest")
        run("/usr/bin/xcrun", "stapler", "validate", image)
        run("/usr/sbin/spctl", "--assess", "--type", "open", "--context", "context:primary-signature", image)
    run(HDIUTIL, "verify", image)
    with mounted_read_only(image) as mount:
        shortcut = mount / "Applications"
        visible = {p.name for p in mount.iterdir() if not p.name.startswith(".")}
        if visible != {APP, "Applications"} or not shortcut.is_symlink() or os.readlink(shortcut) != "/Applications":
            raise ValueError("Expected only OneTagger.app and the Applications shortcut")
        app = mount / APP
        if (bundle_contents(app) != bundle_contents(extracted_app)
                or verified_identity(app, team) != verified_identity(extracted_app, team)):
            raise ValueError("Mounted app differs from the app ZIP")
        if signing is not None:
            run("/usr/bin/xcrun", "stapler", "validate", app)
            run("/usr/sbin/spctl", "--assess", "--type", "execute", app)
