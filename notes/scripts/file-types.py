#!/usr/bin/env python3
"""The files each package says Halo notes opens where they are (Open With), from the one list of them
(`CODE_EXTS` in crates/core/src/doc_kind.rs, `MARKDOWN_EXTS` in src/local_files.rs), PDFs, HTML pages and Excalidraw boards:

    packaging/macos/file-types.xml     into Info.plist (scripts/release.sh, scripts/preview.sh)
    packaging/windows/file-types.iss   into the installer's [Registry] (halo-notes.iss)

Never as the default app: an Alternate on macOS, OpenWithProgids and SupportedTypes on Windows. Linux's
list is a line of MIME types in packaging/linux/*.desktop: text/plain covers what the system knows as text.
Run it after changing either list; a test (`packages_declare_what_opens`) says when it was not.
"""
from pathlib import Path
import re

repo = Path(__file__).resolve().parent.parent
listed = lambda file, name: re.findall(r'"([^"]+)"', re.sub(r"//.*", "", re.search(rf"const {name}[^=]*= &?\[(.*?)\];", (repo / file).read_text(), re.S)[1]))
code = listed("crates/core/src/doc_kind.rs", "CODE_EXTS")
markdown = listed("src/local_files.rs", "MARKDOWN_EXTS")
html = ["html", "htm"]

strings = lambda v: "<array>" + "".join(f"<string>{x}</string>" for x in v) + "</array>"


def kind(name, key, values, more="", role="Editor"):
    return (f"  <dict>\n    <key>CFBundleTypeName</key><string>{name}</string>\n    <key>CFBundleTypeRole</key><string>{role}</string>\n"
            f"    <key>LSHandlerRank</key><string>Alternate</string>\n    <key>{key}</key>{strings(values)}\n{more}  </dict>\n")


md_uti = "net.daringfireball.markdown"
mac = f"""<!-- Made by scripts/file-types.py; change the lists it names, not this. -->
<key>UTImportedTypeDeclarations</key><array><dict>
    <key>UTTypeIdentifier</key><string>{md_uti}</string>
    <key>UTTypeDescription</key><string>Markdown</string>
    <key>UTTypeConformsTo</key><array><string>public.plain-text</string></array>
    <key>UTTypeTagSpecification</key><dict>
      <key>public.filename-extension</key>{strings(markdown)}
      <key>public.mime-type</key><string>text/markdown</string>
    </dict>
  </dict></array>
<key>CFBundleDocumentTypes</key><array>
"""
mac += kind("Markdown", "LSItemContentTypes", [md_uti], f"    <key>CFBundleTypeExtensions</key>{strings(markdown)}\n")
mac += kind("PDF", "LSItemContentTypes", ["com.adobe.pdf"])
mac += kind("HTML", "LSItemContentTypes", ["public.html"], role="Viewer")
mac += kind("Excalidraw", "CFBundleTypeExtensions", ["excalidraw"])
mac += kind("Text and Code", "LSItemContentTypes", ["public.plain-text", "public.source-code", "public.script", "public.json", "public.yaml", "public.css", "public.log"])
mac += "  <!-- By extension: macOS knows no type for most of these (.rs, .go, .vue), so no type above covers them. -->\n"
mac += kind("Code", "CFBundleTypeExtensions", code)
mac += kind("Folder", "LSItemContentTypes", ["public.folder"]) + "</array>\n"
(repo / "packaging/macos/file-types.xml").write_text(mac)

app = r"Software\Classes\Applications\halo_notes.exe"
q = lambda key, name="", data="", flags="": f'Root: HKA; Subkey: "{key}"; ValueType: string; ValueName: "{name}"; ValueData: "{data}"; ' + (f"Flags: {flags}; " if flags else "") + "Check: not IsStage"
run = r'""{app}\halo_notes.exe"" ""%1""'
win = ["; Made by scripts/file-types.py; change the lists it names, not this."]
for prog, name, exts in (("HaloNotes.Markdown", "Markdown", markdown), ("HaloNotes.Pdf", "PDF", ["pdf"]), ("HaloNotes.Html", "HTML", html), ("HaloNotes.Excalidraw", "Excalidraw", ["excalidraw"])):
    base = rf"Software\Classes\{prog}"
    win += [q(base, data=name, flags="uninsdeletekey"), q(base + r"\DefaultIcon", data=r"{app}\halo_notes.exe,0"), q(base + r"\shell\open\command", data=run)]
    win += [q(rf"Software\Classes\.{e}\OpenWithProgids", prog, flags="uninsdeletevalue") for e in exts]
win += ["; Code and text: listed under Open with, by the program itself.", q(app, "FriendlyAppName", "Halo notes", "uninsdeletekey"), q(app + r"\shell\open\command", data=run)]
win += [q(app + r"\SupportedTypes", f".{e}") for e in [*markdown, "pdf", *html, "excalidraw", *code]]
(repo / "packaging/windows/file-types.iss").write_text("\n".join(win) + "\n")
