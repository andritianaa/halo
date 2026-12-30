"""#965. The picture's top is outside the viewport on a desktop display."""
import os
from pathlib import Path
import runpy

os.environ['CAPTION_SCROLLED'] = '1'
runpy.run_path(str(Path(__file__).with_name('issue_caption.py')))
