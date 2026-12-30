#!/usr/bin/env python3
"""Builds halo.araylab.com: build.py <output folder>.

home.html and halo-notes.html are written by hand and take their words from i18n/<language>.json; docs/<language>/*.md use
the small Markdown below, and changelog/<language>.md too: a version shows there once it is published. French is the original: every link in the sources is a French address, and
is turned into the page's own language here. Only the site's own files are replaced: the updates/
and download/ folders of the output belong to server/release/publish.py.
"""
import hashlib
import html
import json
import re
import shutil
import sys
import unicodedata
from pathlib import Path

HERE = Path(__file__).resolve().parent
SITE = "https://halo.araylab.com"
MENU = [
    ("menu_start", ["index", "installer", "encoche"]),
    ("menu_daily", ["musique", "fichiers", "organisation", "captures", "texte"]),
    ("menu_pc", ["securite", "reseau", "ordinateur"]),
    ("menu_note", ["halo-notes", "halo-notes-raccourcis"]),
    ("menu_help", ["raccourcis", "mises-a-jour", "depannage"]),
    ("menu_legal", ["conditions", "confidentialite", "licence"]),
]
ORDER = [name for _, names in MENU for name in names]
LANGUAGES = {"fr": "Français", "en": "English", "es": "Español", "de": "Deutsch", "it": "Italiano", "pt": "Português"}
# The pages' addresses outside French.
ENGLISH = {
    "installer": "install", "encoche": "notch", "musique": "music", "fichiers": "file-shelf",
    "organisation": "tasks-and-focus", "captures": "capture", "texte": "search-and-text", "securite": "privacy",
    "reseau": "network", "ordinateur": "system", "halo-notes-raccourcis": "halo-notes-shortcuts",
    "raccourcis": "shortcuts", "mises-a-jour": "updates", "depannage": "troubleshooting",
    "conditions": "terms", "confidentialite": "privacy-policy", "licence": "license",
}


MONTHS = {
    "fr": "janvier février mars avril mai juin juillet août septembre octobre novembre décembre",
    "en": "January February March April May June July August September October November December",
    "es": "enero febrero marzo abril mayo junio julio agosto septiembre octubre noviembre diciembre",
    "de": "Januar Februar März April Mai Juni Juli August September Oktober November Dezember",
    "it": "gennaio febbraio marzo aprile maggio giugno luglio agosto settembre ottobre novembre dicembre",
    "pt": "janeiro fevereiro março abril maio junho julho agosto setembro outubro novembro dezembro",
}
DATES = {"en": "{month} {day}, {year}", "de": "{day}. {month} {year}", "es": "{day} de {month} de {year}", "pt": "{day} de {month} de {year}"}


def date(stamp, lang):
    year, month, day = (int(part) for part in stamp[:10].split("-"))
    return DATES.get(lang, "{day} {month} {year}").format(day=day, month=MONTHS[lang].split()[month - 1], year=year)


def home(lang):
    return "/" if lang == "fr" else f"/{lang}/"


def notes(lang):
    return home(lang) + "halo-notes"


def changelog(lang):
    return home(lang) + "changelog"


def link(lang, name):
    if name == "index":
        return home(lang) + "docs/"
    return home(lang) + "docs/" + (name if lang == "fr" else ENGLISH.get(name, name))


def slug(text):
    plain = unicodedata.normalize("NFD", re.sub("[’']", " ", text)).encode("ascii", "ignore").decode().lower()
    return re.sub(r"[^a-z0-9]+", "-", plain).strip("-")


def keys(match, word):
    return f" {word} ".join(
        '<span class="keys">' + "".join(f"<kbd>{part.strip()}</kbd>" for part in chord.split("+")) + "</span>"
        for chord in match[1].split(" / ")
    )


def inline(text, words):
    text = html.escape(text, quote=False)
    text = re.sub(r"\[\[(.+?)\]\]", lambda match: keys(match, words["key_or"]), text)
    text = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", text)
    text = re.sub(r"`([^`]+)`", r"<code>\1</code>", text)
    text = re.sub(r"\[([^\]]+)\]\(([^)]+)\)", r'<a href="\2">\1</a>', text)
    # A French colon or question mark never starts a line.
    return glue(text) if words["lang"] == "fr" else text


def glue(text):
    return re.sub(r" ([:;?!»])", "\u00a0\\1", text).replace("« ", "«\u00a0")


def markdown(source, words):
    """Headings, paragraphs, lists, tables, notes and pictures: what the documentation uses."""
    out, titles = [], []
    for block in re.split(r"\n\s*\n", source.strip()):
        lines = block.split("\n")
        first = lines[0]
        if match := re.match(r"(##+) (.+)", first):
            level, name = len(match[1]), match[2]
            if level == 2:
                titles.append((slug(name), name))
            out.append(f'<h{level} id="{slug(name)}">{inline(name, words)}</h{level}>')
            if rest := "\n".join(lines[1:]).strip():
                out.append(markdown(rest, words)[0])
        elif match := re.fullmatch(r"!\[(.+)\]\((.+)\)", block):
            out.append(
                f'<img class="shot" src="{match[2]}" alt="{html.escape(match[1])}" '
                'width="{}" height="{}" loading="lazy">'.format(*size(match[2].rsplit("/", 1)[1]))
            )
        elif re.match(r"(-|\d+\.) ", first):
            tag = "ul" if first.startswith("-") else "ol"
            items = re.split(r"\n(?=(?:-|\d+\.) )", block)
            out.append(
                f"<{tag}>"
                + "".join("<li>" + inline(re.sub(r"^(-|\d+\.) ", "", item).replace("\n", " "), words) + "</li>" for item in items)
                + f"</{tag}>"
            )
        elif first.startswith("|"):
            rows = [[cell.strip() for cell in line.strip("|").split("|")] for line in lines]
            head = "".join(f"<th>{inline(cell, words)}</th>" for cell in rows[0])
            body = "".join("<tr>" + "".join(f"<td>{inline(cell, words)}</td>" for cell in row) + "</tr>" for row in rows[1:])
            out.append(f"<table><thead><tr>{head}</tr></thead><tbody>{body}</tbody></table>")
        elif first.startswith("> "):
            out.append('<p class="note">' + inline(" ".join(line.lstrip("> ") for line in lines), words) + "</p>")
        else:
            out.append(f"<p>{inline(' '.join(lines), words)}</p>")
    return "\n".join(out), titles


def size(name):
    """A WebP picture's width and height, from its first bytes."""
    data = next((HERE / "static/img").rglob(name)).read_bytes()[:30]
    if data[12:16] == b"VP8 ":
        width, height = (int.from_bytes(data[at : at + 2], "little") & 0x3FFF for at in (26, 28))
        return width, height
    if data[12:16] == b"VP8X":
        return tuple(int.from_bytes(data[at : at + 3], "little") + 1 for at in (24, 27))
    bits = int.from_bytes(data[21:25], "little")
    return (bits & 0x3FFF) + 1, (bits >> 14 & 0x3FFF) + 1


def document(path):
    head, body = path.read_text("utf-8").split("\n\n", 1)
    meta = dict(line.split(": ", 1) for line in head.split("\n"))
    return meta, body


def installer(out):
    """The newest installer's name and address. Its name carries the version, for the visitor's own folder."""
    feed = out / "updates/releases.json"
    releases = json.loads(feed.read_text("utf-8")) if feed.exists() else []
    newest = next((release["tag_name"] for release in releases if not release["prerelease"]), None)
    if not newest:
        return "Halo-Setup.exe", "/download/latest/Halo-Setup.exe"
    name = f"Halo-Setup-{newest[1:]}.exe"
    if not (out / "download" / newest / name).exists():
        sys.exit(f"{name} is not in download/{newest}/")
    return name, f"/download/{newest}/{name}"


def versions(out, lang, words):
    """The changelog: the published versions, newest first, each with its date and its installer."""
    meta, source = document(HERE / f"changelog/{lang}.md")
    texts = {part.split("\n", 1)[0].strip(): part.split("\n", 1)[1] for part in re.split(r"^## ", source, flags=re.M)[1:]}
    feed = out / "updates/releases.json"
    published = [each for each in json.loads(feed.read_text("utf-8")) if not each["prerelease"]] if feed.exists() else []
    menu, body = "", ""
    for release in published:
        version = release["tag_name"][1:]
        if version not in texts:
            sys.exit(f"changelog/{lang}.md does not have {version}")
        address = f"/download/v{version}/Halo-Setup-{version}.exe"
        menu += f'<a href="#{slug(version)}">{version}</a>'
        body += (
            f'<h2 id="{slug(version)}">{version}</h2><p><time datetime="{release["published_at"][:10]}">{date(release["published_at"], lang)}</time>. '
            f'<a href="{address}">{meta["download"]}</a></p>' + re.sub(r'<h3 id="[^"]*">', "<h3>", markdown(texts[version], words)[0])
        )
    page = (
        f'<div class="doc"><nav class="doc-side" aria-label="{meta["menu"]}">{menu}</nav>'
        f'<article><h1>{meta["title"]}</h1><p class="lead">{meta["lead"]}</p>{body}</article></div>'
    )
    return meta, page


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    out = Path(sys.argv[1])
    layout = (HERE / "layout.html").read_text("utf-8")
    setup, download = installer(out)
    for folder in ("static", "docs"):
        shutil.rmtree(out / folder, ignore_errors=True)
    shutil.copytree(HERE / "static", out / "static")
    # A changed file gets a new address, so that browsers may keep it for a year.
    mark = hashlib.sha256()
    for path in sorted((HERE / "static").rglob("*.*")):
        mark.update(path.read_bytes())
    version = mark.hexdigest()[:10]

    # Addresses inside the site's own scripts and styles too.
    stamp = lambda text: re.sub(r"((?:/static|\.\.)/(?:css|js|img|fonts)/[\w./-]+\.(?:css|js|webp|svg|png|woff2))", rf"\1?v={version}", text)
    for path in [*(out / "static/js").glob("*.js"), *(out / "static/css").glob("*.css")]:
        path.write_text(stamp(path.read_text("utf-8")), "utf-8")

    urls = []
    words, desks, pages, titles = {}, {}, {}, {}
    for lang in LANGUAGES:
        source = json.loads((HERE / f"i18n/{lang}.json").read_text("utf-8"))
        words[lang] = source["site"] | {"lang": lang, "code": lang.upper(), "shots": "fr" if lang == "fr" else "en"}
        words[lang] |= {f"h_{name}": inline(text, words[lang]) if "[[" in text else glue(text) if lang == "fr" else text for name, text in source["notes"].items()}
        desks[lang] = source["desk"]
        words[lang]["features"] = "\n".join(
            f'<div class="group"><h3><a href="/docs/{page}">{name}</a></h3><dl>'
            + "".join(f"<div><dt>{title}</dt><dd>{text}</dd></div>" for title, text in items)
            + "</dl></div>"
            for page, name, items in source["features"]
        )
        pages[lang] = {path.stem: document(path) for path in (HERE / f"docs/{lang}").glob("*.md")}
        if set(ORDER) != set(pages[lang]):
            sys.exit(f"The menu and docs/{lang}/ differ: {set(ORDER) ^ set(pages[lang])}")
        titles[lang] = {name: markdown(source, words[lang])[1] for name, (_, source) in pages[lang].items()}
        for name in ORDER:
            if len(titles[lang][name]) != len(titles["fr"][name]):
                sys.exit(f"docs/{lang}/{name}.md does not have the headings of the French page")

    history = {lang: versions(out, lang, words[lang]) for lang in LANGUAGES}
    for lang in LANGUAGES:
        words[lang]["changelog"] = history[lang][0]["menu"]

    def localize(page, lang):
        """French addresses to this language's, and the pictures in French or in English."""

        def address(match):
            name, anchor = match[1] or "index", match[2]
            if anchor:
                at = [each for each, _ in titles["fr"][name]].index(anchor)
                anchor = titles[lang][name][at][0]
            return f'href="{link(lang, name)}{"#" + anchor if anchor else ""}"'

        page = re.sub(r'href="/docs/([\w-]*)(?:#([\w-]+))?"', address, page)
        page = page.replace('href="/halo-notes"', f'href="{notes(lang)}"').replace('href="/changelog"', f'href="{changelog(lang)}"')
        page = re.sub(r'href="/(#[\w-]+)?"', lambda match: f'href="{home(lang)}{match[1] or ""}"', page)
        return re.sub(r"/static/img/((?:app-|notch-|note)[\w-]*\.webp)", rf"/static/img/{words[lang]['shots']}/\1", page)

    def write(where, title, description, body, kind, lang):
        """`where` gives the page's address in a language."""
        address = where(lang)
        texts = words[lang]
        languages = "".join(
            f'<li><a href="{where(other)}" hreflang="{other}" lang="{other}"{" aria-current=true" if other == lang else ""}>'
            f'<img src="/static/img/flags/{other}.svg" alt="" width="24" height="18">{name}</a></li>'
            for other, name in LANGUAGES.items()
        )
        alternates = "" if kind == "plain" else "\n".join(
            f'<link rel="alternate" hreflang="{code}" href="{SITE}{where(other)}">'
            for code, other in [*((each, each) for each in LANGUAGES), ("x-default", "en")]
        )
        filled = localize(layout.replace("{{body}}", body.replace("{{features}}", words[lang]["features"])), lang)
        fields = texts | {
            "title": html.escape(title),
            "description": html.escape(description),
            "url": SITE + address,
            "kind": kind,
            "download": download,
            "languages": "" if kind == "plain" else languages,
            "alternates": alternates,
            "desk": json.dumps(
                desks[lang] | {
                    "shots": f"/static/img/{texts['shots']}/", "v": version,
                    "networkDoc": link(lang, "reseau"), "computerDoc": link(lang, "ordinateur"),
                },
                ensure_ascii=False,
            ).replace("<", "\\u003c"),
        }
        page = re.sub(r"\{\{(\w+)\}\}", lambda match: fields[match[1]], filled)
        page = stamp(page)
        plain = kind == "plain"
        target = out / address.strip("/") / ("404.html" if plain else "index.html")
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(page, "utf-8")
        if not plain:
            urls.append(address)

    for lang in LANGUAGES:
        if lang != "fr":
            shutil.rmtree(out / lang, ignore_errors=True)
        texts = words[lang]
        write(home, texts["title"], texts["description"], (HERE / "home.html").read_text("utf-8"), "home", lang)
        write(notes, texts["h_title"], texts["h_description"], (HERE / "halo-notes.html").read_text("utf-8"), "notes", lang)
        meta, news = history[lang]
        write(changelog, texts["docs_title"].replace("{title}", meta["menu"]), meta["lead"], news, "docs", lang)
        write(home, texts["lost_title"], texts["lost_heading"], (HERE / "404.html").read_text("utf-8"), "plain", lang)
        for at, name in enumerate(ORDER):
            meta, source = pages[lang][name]
            body, here = markdown(source.replace("Halo-Setup.exe", setup), texts)
            menu = "".join(
                f"<div><p>{texts[group]}</p><ul>"
                + "".join(
                    f'<li><a href="{link("fr", n)}"{" aria-current=page" if n == name else ""}>{pages[lang][n][0]["menu"]}</a></li>'
                    for n in names
                )
                + "</ul></div>"
                for group, names in MENU
            )
            toc = "".join(f'<li><a href="#{anchor}">{inline(text, texts)}</a></li>' for anchor, text in here)
            following = ""
            if at + 1 < len(ORDER):
                after = ORDER[at + 1]
                following = f'<a class="next" href="{link("fr", after)}"><span>{texts["next"]}</span>{pages[lang][after][0]["title"]}</a>'
            content = (
                f'<div class="doc"><details class="doc-menu"><summary>{texts["all_pages"]}</summary><nav aria-label="{texts["nav_docs"]}">{menu}</nav></details>'
                f'<nav class="doc-side" aria-label="{texts["nav_docs"]}">{menu}</nav>'
                f'<article><h1>{inline(meta["title"], texts)}</h1><p class="lead">{inline(meta["lead"], texts)}</p>{body}{following}</article>'
                + (f'<nav class="toc" aria-label="{texts["on_page"]}"><p>{texts["on_page"]}</p><ul>{toc}</ul></nav>' if here else "")
                + "</div>"
            )
            where = lambda other, name=name: link(other, name)
            write(where, texts["docs_title"].replace("{title}", meta["title"]), meta["lead"], content, "docs", lang)

    (out / "robots.txt").write_text(f"User-agent: *\nAllow: /\nSitemap: {SITE}/sitemap.xml\n", "utf-8")
    (out / "sitemap.xml").write_text(
        '<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">'
        + "".join(f"<url><loc>{SITE}{url}</loc></url>" for url in urls)
        + "</urlset>\n",
        "utf-8",
    )
    # Every address the site links to must exist.
    broken = set()
    for page in [*out.glob("*.html"), *(page for folder in ("docs", "halo-notes", "changelog", *LANGUAGES) for page in (out / folder).rglob("*.html"))]:
        text = page.read_text("utf-8")
        for address in re.findall(r'(?:href|src)="(/[^"]*)"', text):
            address, _, anchor = address.partition("#")
            address = address.split("?")[0]
            if address.startswith(("/download/", "/updates/")):
                continue
            target = out / address.strip("/")
            target = target / "index.html" if target.is_dir() or not target.suffix else target
            if not target.exists() or (anchor and f'id="{anchor}"' not in target.read_text("utf-8")):
                broken.add(f"{address}#{anchor} in {page}")
    if broken:
        sys.exit("Broken links:\n" + "\n".join(sorted(broken)))
    print(f"{len(urls)} pages in {out}")


if __name__ == "__main__":
    main()
