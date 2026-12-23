"""Renode capture sequence for Spirograph.

Run from xous-dev-toolkit:
    python3 scripts/renode_capture.py --app spirograph --script ../precursor-spirograph/capture.py

Contract: run(ctl, outdir) -> number of failed steps. The app is already launched.
"""
import os


def run(ctl, outdir) -> int:
    failures = 0

    def shot(name):
        nonlocal failures
        if not ctl.try_screenshot(os.path.join(outdir, name)):
            failures += 1

    ctl.sleep(4.0)
    shot("01_drawing.png")
    ctl.inject_line("")                 # finish at once
    ctl.sleep(1.0)
    shot("02_ink.png")
    ctl.inject_line(" ")                # draw another one over it
    ctl.timed_key("Left", after=1.0)
    ctl.inject_line("")
    ctl.sleep(1.0)
    shot("03_two.png")
    return failures
