"""#979. Exercise the Windows shim's --cli path without relying on shell encodings."""
from pathlib import Path
import json
import os
import subprocess
import tempfile
import time

app = Path(os.environ['FDL_BIN']).resolve()
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    lib = root/'notes'
    lib.mkdir()
    env = dict(os.environ, HALO_NOTES_NO_TELEMETRY='1', HALO_NOTES_HOME=str(lib), HALO_NOTES_CLOUD_HOME=str(root/'cloud'))
    def run(*args, fail=False):
        proc = subprocess.run([app, '--cli', '--library', lib, *args], env=env, stdin=subprocess.DEVNULL,
                              capture_output=True, timeout=30)
        assert (proc.returncode != 0) == fail, (args, proc.stderr)
        return proc.stdout.decode('utf-8')
    body = '\n\n'.join(f'季度计划 {n} 中文测试 🖋️' for n in range(7)) + '\n'
    for i in range(720):
        (lib/f'记录{i:04}.md').write_bytes(body.encode())
    for verb, target in [('outline','记录0320.md'), ('read','记录0320.md'), ('find','季度计划')]:
        t = time.monotonic()
        result = run(verb, target)
        print(verb, round((time.monotonic()-t)*1000,1), 'ms', len(result.encode()), 'bytes')
        if verb == 'find':
            assert 'more blocks match' in result
            detail = json.loads(run('find',target,'--json'))
            assert detail['total'] == 720 and len(detail['results'][0]['hits']) == 5
        elif verb == 'read':
            assert '中文测试 🖋️' in result
    brief = run('skill','--compact')
    assert '--md-file' in brief and '--dry-run' in brief and len(brief.encode()) < 9000
    print('skill',len(run('skill').encode()),'compact',len(brief.encode()))
    src = root/'带 空格的稿件.md'
    src.write_bytes(('\ufeff## 计划\r\n\r\n' + '中文 "引号" 和 '+chr(96)+'x'+chr(96)+' 🖋️\r\n\r\n' + '正文'*20000).encode())
    run('new','会议','--kind','md','--md-file',src)
    content = run('read','会议.md','--max-chars','0')
    assert '中文' in content and '🖋️' in content and content.count('正文') == 20000
    src.write_bytes('第二段'.encode())
    run('insert','会议.md','--end','--md-file',src)
    assert '第二段' in run('read','会议.md','--max-chars','0')
    src.write_bytes('已定稿'.encode())
    run('replace','会议.md#计划','--section','--md-file',src)
    assert run('read','会议.md').strip() == '已定稿'
    saved = (lib/'会议.md').read_bytes()
    src.write_bytes(b'\xff')
    run('insert','会议.md','--end','--md-file',src,fail=True)
    run('replace','会议.md','--md','other','--md-file',src,fail=True)
    assert (lib/'会议.md').read_bytes() == saved
