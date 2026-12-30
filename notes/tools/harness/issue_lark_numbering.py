"""#1019. Save and reopen numbered Feishu content; only the explicit heading belongs in the outline."""
import json,os,subprocess,sys,tempfile
from pathlib import Path
import xml.etree.ElementTree as ET
out=Path(os.environ['SHOTS_DIR']).resolve()
out.mkdir(parents=True,exist_ok=True)
with tempfile.TemporaryDirectory() as tmp:
    root=Path(tmp)
    lib=root/'notes'
    (lib/'.quiet').mkdir(parents=True)
    (lib/'.quiet/preferences.json').write_text(json.dumps(dict(language='en', appearance='light', auto_update=False,quick_hotkey=False,remote_images=False,seen_version='9.9.9')))
    (lib/'Report.xml').write_text('<title>Report</title>\n<p>Start</p>\n')
    (lib/'Other.md').write_text('Other page\n')
    page=root/'source.html'
    page.write_text("""<div data-lark-html-role="root"><ol><li><h3>项目进展</h3></li><li><div style="font-size:20px">有序正文</div></li></ol><p style="font-size:20px">普通正文</p><p style="font-size:14px">这是一段较长的说明用于模拟飞书文档中占正文多数的默认字号</p></div>""", encoding="utf-8")
    mod='cmd' if sys.platform=='darwin' else 'ctrl'
    script=root/'steps'
    script.write_text(f"""resize 1080 720
wait 1600
row Report
wait 780
clicktext Start
key {mod}-right
key enter
wait 400
clip clear
clip html {page}
key {mod}-v
wait 950
key {mod}-s
wait 700
row Other
wait 600
showing Other
row Report
wait 600
showing Report
""", encoding="utf-8")
    subprocess.run([sys.executable,"-X","utf8",Path(__file__).with_name('run.py'),script,lib,out],check=True,env=dict(os.environ,FDL_LIB_NAME='lib'))
    saved=(out/'lib'/'Report.xml').read_text(encoding='utf-8')
    print(saved[:750],flush=True)
    doc=ET.fromstring('<doc>'+saved+'</doc>')
    assert [(x.tag,x.text) for x in doc.iter() if x.tag in ('h1','h2','h3','h4','h5','h6')]==[('h3','项目进展')]
    assert doc.find('h3').get('seq')=='auto'
    assert doc.findtext('ol/li')=='有序正文'
    assert any(x.text=='普通正文' for x in doc.findall('p'))
