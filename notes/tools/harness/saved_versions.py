"""Capture the intermediate on-disk state before and after one editor undo."""
import os
from pathlib import Path
import subprocess
import sys
import time
import xml.etree.ElementTree as ET


def versions(steps, library, out, name):
    target = out/'lib'/name
    states = []
    with subprocess.Popen([sys.executable, Path(__file__).with_name('run.py'), steps, library, out],
                          env=dict(os.environ, FDL_LIB_NAME='lib')) as proc:
        while proc.poll() is None:
            try:
                data = target.read_text()
                if data and (not states or data != states[-1]):
                    states.append(data)
            except FileNotFoundError:
                pass
            time.sleep(.08)
    assert proc.returncode == 0
    def parse(text):
        return ET.fromstring('<doc>'+text+'</doc>')
    return [parse(x) for x in states], parse(target.read_text())
