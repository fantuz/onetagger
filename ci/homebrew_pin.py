"""Check the tap's published source or prepare a formula-only release update."""

import argparse
import os
from pathlib import Path
import re
import urllib.error

from release import GitHub, optional, source_text, tag_commit
from release_tools import FORMULA, ROOT, formula_pin, version_key

REPO = "fantuz/onetagger"


def newest_version(api):
    versions = []
    page = 1
    while True:
        releases = api(f"releases?per_page=100&page={page}")
        for release in releases:
            tag = release["tag_name"]
            if release["draft"] or release["prerelease"] or not tag.startswith("v"):
                continue
            try:
                number = version_key(tag[1:])
            except ValueError:
                continue
            versions.append((number, tag[1:]))
        if len(releases) < 100:
            break
        page += 1
    if not versions:
        raise ValueError("No stable OneTagger release has been published")
    return max(versions)[1]


def published_source(api, version):
    version_key(version)
    tag = "v" + version
    release = api("releases/tags/" + tag)
    source = release["target_commitish"]
    if (release["tag_name"] != tag or release["draft"] or release["prerelease"]
            or not release["published_at"] or not re.fullmatch(r"[0-9a-f]{40}", source)):
        raise ValueError(f"{tag} must be a published stable release with an exact source commit")
    marker = f"<!-- onetagger-release:{source} -->"
    body = release["body"] or ""
    if body.count("<!-- onetagger-release:") != 1 or marker not in body or tag_commit(api, tag) != source:
        raise ValueError(f"{tag} differs from its published release source")
    if source_text(api, "VERSION", source).strip() != version:
        raise ValueError(f"VERSION at the published commit differs from {tag}")
    return source


def updated_formula(formula, version, source):
    pin = formula_pin(formula)
    if pin["version"] == version:
        if pin["revision"] != source:
            raise ValueError(f"The existing v{version} pin identifies a different commit")
        return formula
    if version_key(pin["version"]) > version_key(version):
        raise ValueError("The formula pins a newer version than the published release")
    formula = (formula[:pin.start("version")] + version + formula[pin.end("version"):pin.start("revision")]
               + source + formula[pin.end("revision"):])
    # Homebrew's integer recipe revision starts again at zero with a new version.
    return re.sub(r"(?m)^  revision [0-9]+[ \t]*(?:#[^\n]*)?\n", "", formula)


def formula_tree(api, base_tree, formula):
    return api("git/trees", "POST", {"base_tree": base_tree, "tree": [
        {"path": FORMULA.as_posix(), "mode": "100644", "type": "blob", "content": formula}]})["sha"]


def create_candidate(api, branch, base, original, formula, tag):
    head = base["sha"]
    base_tree = base["commit"]["tree"]["sha"]
    ref_path = "git/ref/heads/" + branch
    existing = optional(api, ref_path)
    if existing is None:
        tree = formula_tree(api, base_tree, formula)
        commit = api("git/commits", "POST", {"message": f"Pin Homebrew OneTagger to {tag}",
                     "tree": tree, "parents": [head]})["sha"]
        try:
            api("git/refs", "POST", {"ref": "refs/heads/" + branch, "sha": commit})
            return
        except urllib.error.HTTPError as error:
            if error.code != 422:
                raise
            existing = optional(api, ref_path)
            if existing is None:
                raise
    # Never move an existing ref. Reuse its PR across unrelated changes on the
    # default branch only if the entire candidate tree is the intended change.
    previous = api("git/commits/" + existing["object"]["sha"])
    collision = f"Inspect https://github.com/{REPO}/tree/{branch}: existing candidate differs"
    if len(previous["parents"]) != 1:
        raise ValueError(collision)
    parent = previous["parents"][0]["sha"]
    if parent != head:
        if (api(f"compare/{parent}...{head}")["status"] != "ahead"
                or source_text(api, FORMULA.as_posix(), parent) != original):
            raise ValueError(collision)
        base_tree = api("git/commits/" + parent)["tree"]["sha"]
    if previous["tree"]["sha"] != formula_tree(api, base_tree, formula):
        raise ValueError(collision)


def prepare(api, default, create_branch):
    base = api(f"branches/{default}")["commit"]
    head = base["sha"]
    version = newest_version(api)
    source = published_source(api, version)
    if (api(f"compare/{source}...{head}")["status"] not in ("ahead", "identical") or
            version_key(source_text(api, "VERSION", head).strip()) < version_key(version)):
        raise ValueError(f"Published v{version} does not match the history of {default}")
    original = source_text(api, FORMULA.as_posix(), head)
    formula = updated_formula(original, version, source)
    if formula == original:
        return {}, f"Homebrew already pins v{version} to `{source}`."
    branch = f"automation/homebrew-v{version}"
    if not create_branch:
        return {}, f"Dry run verified v{version} at `{source}`. The formula on `{default}` needs an update."
    create_candidate(api, branch, base, original, formula, "v" + version)
    compare = f"https://github.com/{REPO}/compare/{default}...{branch}?expand=1"
    return {"base": default, "branch": branch, "tag": "v" + version}, f"[Open or review the Homebrew pin PR]({compare})."


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("check", help="verify the formula against the public release, tag and VERSION")
    sub.add_parser("prepare", help="preview the update").add_argument("--create-branch", action="store_true")
    args = parser.parse_args()
    api = GitHub(REPO)
    if args.command == "check":
        pin = formula_pin((ROOT / FORMULA).read_text(encoding="utf-8"))
        if published_source(api, pin["version"]) != pin["revision"]:
            raise ValueError("The formula revision differs from the published release commit")
        print(f"Verified published formula source v{pin['version']} at {pin['revision']}")
        return
    outputs, message = prepare(api, os.environ.get("RELEASE_DEFAULT_BRANCH", "master"), args.create_branch)
    print(message)
    if "GITHUB_STEP_SUMMARY" in os.environ:
        with Path(os.environ["GITHUB_STEP_SUMMARY"]).open("a", encoding="utf-8") as summary:
            print(message, file=summary)
    if "GITHUB_OUTPUT" in os.environ:
        with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as out:
            for key, value in outputs.items():
                print(f"{key}={value}", file=out)


if __name__ == "__main__":
    main()
