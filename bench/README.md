# Benchmarks

Numbers about how fast and how big the program is, kept as data and turned into tables.

- `tasks/*.json` define what is measured (the same four on every machine and every version).
- `run.py` runs them against `target/release/topslate` and writes one JSON file in `results/`: the
  machine (processor, cores, memory, operating system, the one-minute load average at the start),
  the program (commit, whether the tree had uncommitted changes, size, media helper version), the
  date, and every run's wall time, processor time (the program's and its helpers'), peak memory
  and page reclaims.
- `entries/*.json` are numbers recorded from other documents (for example the FilmCraft comparison
  in `docs/phases/measurements-2026-11-12.md`). They are not run again and say where they came from.
- `tables.py` writes `RESULTS.md` from both folders. `RESULTS.md` is generated: do not edit it.
  `python3 bench/tables.py --check` fails when it is out of date, and `scripts/check.sh` runs that.
- `test_bench.py` tests the statistics, the spec edit and the tables.

```bash
python3 bench/run.py                       # all tasks, 3 runs each, free stand-ins (about 3 minutes)
python3 bench/run.py --tasks render-edit   # one task
python3 bench/run.py --project target/b1-2026-11-13/batteries-80s.topslate \
    --label "studio (this repository), real pictures"   # a finished project with real pictures
python3 bench/tables.py                    # refresh RESULTS.md
```

## What each task includes

| Task | Starts from | Timed | Not timed |
|---|---|---|---|
| `build-standin` | an empty folder | project creation, all stand-in generation, the render, its checks | the first build of the program |
| `render-cold` | a finished project; kept scene pieces deleted | the whole render: drawing, encoding, sound mix, join, checks | the set-up build or warm-up render |
| `render-unchanged` | a finished project with every piece kept | the sound mix, the join, the checks | the set-up |
| `render-edit` | the same, after the first scene's camera move is changed | one scene drawn again, then as above | the edit itself |

Every run is of the release program, with free stand-ins or a finished project, in a temporary copy:
nothing in the repository or the original project changes. Process start-up and helper start-up are
included, because a person pays for them. Peak memory is the largest resident size of the program or any
helper it ran, from the operating system's own accounting.

## Reading the numbers honestly

- **Stand-ins make small pictures.** The default tasks build the sample with free stand-ins, so
  their memory and render speed are lower than with real 2K pictures. Use `--project` with a real
  project for comparisons with other tools, and give it a label that says so.
- **A busy machine is flagged** when the load average at the start is above 30 percent of the
  cores. Other programs share the processor and the numbers move by 10 to 30 percent.
- **Frames a second is kept only for renders that draw every frame.** A render that reuses scene
  pieces would report a speed for frames it never drew.
- **Wall time is the clock; kernel and user time are the work.** The processor times include the
  media helper processes, so they can add up to more than the wall time.
- **A recorded entry from another tool is not equal work** unless its own note says it is.
- The run is free: nothing is called and nothing is spent. Only the Python standard library is used.
