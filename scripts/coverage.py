"""Checks that each request has a feature and each feature has a test.

coverage/requests.csv has 2,894 requests from 13 apps, each with the features that answer it.
coverage/features.csv has the phase of each feature and the tests that cover it, or "not yet" if it isn't built.

Usage: python3 scripts/coverage.py
"""
import csv
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TEST_FOLDERS = ["src-tauri/core/src", "src-tauri/core/tests", "src-tauri/src", "tests"]


def rows(name):
    with open(ROOT / "coverage" / name, newline="") as file:
        return list(csv.DictReader(file))


def main():
    features = {row["code"]: row for row in rows("features.csv")}
    requests = rows("requests.csv")
    # Two files can share a name, like the queue and its tests.
    texts = {}
    for path in (path for folder in TEST_FOLDERS for path in (ROOT / folder).glob("*.*")):
        texts[path.name] = texts.get(path.name, "") + path.read_text()

    problems = []
    for request in requests:
        codes = request["features"].split()
        if not codes or any(code not in features for code in codes):
            problems.append(f"{request['id']} has no feature: {request['title']}")

    # The rows without a phase are reasons to leave a request out.
    planned = [row for row in features.values() if row["phases"]]
    pending = [row for row in planned if row["tests"] == "not yet"]
    built = [row for row in planned if row not in pending]
    for row in built:
        tests = [test for test in row["tests"].split("|") if test]
        if not tests:
            problems.append(f"{row['code']} {row['name']} has no test")
        for test in tests:
            file, name = test.split(":", 1)
            if name not in texts.get(file, ""):
                problems.append(f"{row['code']} {row['name']}: there is no test “{name}” in {file}")

    codes = {row["code"] for row in built}
    met = sum(bool(set(request["features"].split()) & codes) for request in requests)
    print(f"{len(built)} features with a test answer {met} of {len(requests)} requests")
    print("Not built yet: " + ", ".join(row["name"] for row in pending))
    for problem in problems:
        print(problem)
    sys.exit(bool(problems))


main()
