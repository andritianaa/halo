"""#979. Search snippets in multilingual Markdown, including expanding lower-case mappings."""
import os
from pathlib import Path
import subprocess
import tempfile

out = Path(os.environ['SHOTS_DIR']).resolve()
out.mkdir(exist_ok=True, parents=True)
with tempfile.TemporaryDirectory() as tmp:
    lib = Path(tmp)/'notes'
    lib.mkdir()
    body = 'İ' * 90 + '路线图\n\n预算一\n\n预算二\n\n预算三\n'
    (lib/'计划.md').write_text(body,encoding='utf-8')
    env = dict(os.environ, QUIET_MD_HOME=str(lib), QUIET_CLOUD_HOME=str(Path(tmp)/'cloud'), QUIET_NO_TELEMETRY='1')
    binary = Path(env['FDL_BIN']).resolve()
    command = [binary] if binary.stem == 'quiet' else [binary, '--cli']
    for word in ('路线图', '预算'):
        result = subprocess.run([*command, '--library', lib, 'find', word], env=env, capture_output=True, text=True, timeout=30)
        (out/(word+'.txt')).write_text(result.stdout+result.stderr)
        assert result.returncode == 0, result.stderr
        assert word in result.stdout and '计划.md' in result.stdout
        if word == '路线图':
            assert '…'+'İ'*50+word in result.stdout
        else:
            assert '1 more block matches' in result.stdout
    assert (lib/'计划.md').read_text(encoding='utf-8') == body
