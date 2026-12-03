#!/usr/bin/env python3
"""Writes bench/RESULTS.md from the JSON data. With --check, only says whether it is up to date."""

import os
import sys

import benchlib

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "RESULTS.md")


def main():
    text = benchlib.render_tables(benchlib.load_documents(HERE))
    if "--check" in sys.argv:
        current = open(OUT, encoding="utf-8").read() if os.path.exists(OUT) else None
        if current != text:
            sys.exit("bench/RESULTS.md is out of date: run python3 bench/tables.py")
        print("bench/RESULTS.md is up to date")
        return
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(text)
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()
