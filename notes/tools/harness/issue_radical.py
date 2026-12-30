"""#941. Render real inline formulas, including a control to rule out two empty images."""
from pathlib import Path
import json
import os
import subprocess
import tempfile
from PIL import Image, ImageChops

out = Path(os.environ['SHOTS_DIR']).resolve()
out.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    app = root/'halo_notes'
    app.symlink_to(Path(os.environ['FDL_BIN']).resolve())
    lib = root/'library'
    lib.mkdir()
    env = dict(os.environ, HALO_NOTES_HOME=str(lib), HALO_NOTES_CLOUD_HOME=str(root/'cloud'), HALO_NOTES_NO_TELEMETRY='1', APPIMAGE=str(app))
    forms = [('bare',r'\sqrt n'),('braces',r'\sqrt {n}'),('plain','n')]
    images = []
    for name, tex in forms:
        (lib/'Math.md').write_text('Value $'+tex+'$ .\n')
        target = out/(name+'.png')
        listing = subprocess.check_output([app,'--cli','--library',lib,'blocks','Math.md','--json'],env=env,timeout=60)
        ref = json.loads(listing)['blocks'][0]['ref']
        subprocess.run([app,'--cli','--library',lib,'render','Math.md'+ref,'--png','--out',target],
                       env=env,check=True,timeout=60)
        with Image.open(target) as im:
            images.append(im.convert('RGB'))
    bare, braces, plain = images
    assert bare.size == braces.size and ImageChops.difference(bare,braces).getbbox() is None
    assert bare.size != plain.size or ImageChops.difference(bare,plain).getbbox() is not None
