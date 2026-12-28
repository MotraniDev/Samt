#!/usr/bin/env python3
"""Build an app's offline help: one self-contained, searchable HTML page per language.

    help.py shots HELP_DIR          take the screenshots the config lists
    help.py build HELP_DIR OUT      write OUT/<lang>.html and OUT/open/<lang>-<screen>.html
    help.py check HELP_DIR          fail if a screen or a screenshot is missing

HELP_DIR holds help.toml, pages/<screen>.<lang>.md and shots/<lang>/<name>.png.
"""

import base64
import html
import os
import re
import subprocess
import sys
import tomllib
from pathlib import Path

UI = {
    "ar": {"search": "ابحث في المساعدة", "none": "لا توجد نتائج", "video": "شاهد على يوتيوب (يتطلب الإنترنت)"},
    "fr": {"search": "Chercher dans l’aide", "none": "Aucun résultat", "video": "Voir sur YouTube (Internet requis)"},
    "en": {"search": "Search the help", "none": "Nothing found", "video": "Watch on YouTube (needs internet)"},
}
RTL = {"ar"}

STYLE = """
:root { color-scheme: light dark; --edge: #8884; --accent: #0e6f66; }
* { box-sizing: border-box; }
body { margin: 0; font: 17px/1.8 "IBM Plex Sans Arabic", "Segoe UI", system-ui, sans-serif; }
header { position: sticky; top: 0; background: Canvas; border-bottom: 1px solid var(--edge); padding: 12px 20px; }
h1 { font-size: 1.3rem; margin: 0 0 8px; }
input { width: 100%; font: inherit; padding: 8px 12px; border: 1px solid #888; border-radius: 6px; }
.layout { display: flex; gap: 24px; max-width: 1100px; margin: auto; padding: 20px; }
nav { flex: 0 0 230px; }
nav a { display: block; padding: 4px 0; color: var(--accent); text-decoration: none; }
main { flex: 1; min-width: 0; }
section { border-bottom: 1px solid var(--edge); padding-bottom: 20px; scroll-margin-top: 120px; }
img { max-width: 100%; height: auto; border: 1px solid var(--edge); border-radius: 8px; }
code { direction: ltr; unicode-bidi: isolate; }
.video { display: flex; gap: 12px; align-items: center; border: 1px solid var(--edge); border-radius: 8px; padding: 14px; text-decoration: none; color: inherit; }
.video b { background: #c00; color: #fff; border-radius: 6px; padding: 2px 14px; }
[hidden] { display: none !important; }
@media (max-width: 700px) { .layout { display: block; } }
"""

# Folds the spellings a person would not distinguish when searching.
SCRIPT = """
const fold = s => s.normalize('NFD').replace(/[\\u0300-\\u036f\\u064b-\\u065f\\u0670\\u0640]/g, '')
  .replace(/\\u0649/g, '\\u064a').replace(/\\u0629/g, '\\u0647').toLowerCase();
const sections = [...document.querySelectorAll('section')];
const links = new Map([...document.querySelectorAll('nav a')].map(a => [a.hash.slice(1), a]));
const text = new Map(sections.map(s => [s, fold(s.textContent)]));
document.querySelector('input').addEventListener('input', e => {
  const words = fold(e.target.value).split(/\\s+/).filter(Boolean);
  let shown = 0;
  for (const s of sections) {
    const hit = words.every(w => text.get(s).includes(w));
    s.hidden = !hit; links.get(s.id).hidden = !hit; shown += hit;
  }
  document.getElementById('none').hidden = shown > 0;
});
"""


def fail(message):
    sys.exit(f"help: {message}")


def load(folder):
    config = tomllib.loads((folder / "help.toml").read_text(encoding="utf-8"))
    for key in ("title", "languages", "screens"):
        if key not in config:
            fail(f"help.toml has no '{key}'")
    for name in [*config["screens"], *config["languages"]]:
        if not re.fullmatch(r"[a-z0-9-]+", name):
            fail(f"'{name}': use lowercase letters, digits and hyphens")
    return config


def inline(text):
    text = html.escape(text)
    text = re.sub(r"`([^`]+)`", r"<code>\1</code>", text)
    text = re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", text)
    return re.sub(r"\[([^\]]+)\]\((https://[^)\s]+|#[a-z0-9-]+)\)", r'<a href="\2">\1</a>', text)


def shot(folder, lang, name, alt):
    path = folder / "shots" / lang / f"{name}.png"
    if not re.fullmatch(r"[a-z0-9-]+", name) or not path.is_file():
        fail(f"missing screenshot {lang}/{name}.png")
    data = base64.b64encode(path.read_bytes()).decode()
    return f'<p><img alt="{html.escape(alt)}" src="data:image/png;base64,{data}"></p>'


def page(folder, lang, screen):
    """One page as (title, html). Supports ## and ###, lists, **bold**, `code`, links,
    ![alt](shot:name) and a line 'youtube: VIDEO_ID | title'."""
    path = folder / "pages" / f"{screen}.{lang}.md"
    if not path.is_file():
        fail(f"missing page {path.name}")
    out, title, list_tag = [], None, None

    def close_list():
        nonlocal list_tag
        if list_tag:
            out.append(f"</{list_tag}>")
            list_tag = None

    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        item = re.match(r"(?:(-)|\d+\.) +(.*)", line)
        if item:
            tag = "ul" if item[1] else "ol"
            if tag != list_tag:
                close_list()
                out.append(f"<{tag}>")
                list_tag = tag
            out.append(f"<li>{inline(item[2])}</li>")
            continue
        close_list()
        if not line:
            continue
        if picture := re.fullmatch(r"!\[([^\]]*)\]\(shot:([^)]+)\)", line):
            out.append(shot(folder, lang, picture[2], picture[1]))
        elif video := re.fullmatch(r"youtube: *([\w-]{11}) *\| *(.+)", line):
            out.append(
                f'<p><a class="video" target="_blank" rel="noopener" href="https://www.youtube.com/watch?v={video[1]}">'
                f"<b>▶</b><span>{html.escape(video[2])}<br><small>{UI[lang]['video']}</small></span></a></p>"
            )
        elif heading := re.fullmatch(r"(##+) +(.*)", line):
            if title is None:
                title = heading[2]
                out.append(f"<h2>{inline(title)}</h2>")
            else:
                out.append(f"<h3>{inline(heading[2])}</h3>")
        else:
            out.append(f"<p>{inline(line)}</p>")
    close_list()
    if title is None:
        fail(f"{path.name} has no '## title' line")
    return title, "\n".join(out)


def render(folder, config, lang):
    if lang not in UI:
        fail(f"no interface words for language '{lang}'")
    pages = [(screen, *page(folder, lang, screen)) for screen in config["screens"]]
    nav = "\n".join(f'<a href="#{s}">{html.escape(t)}</a>' for s, t, _ in pages)
    body = "\n".join(f'<section id="{s}">\n{b}\n</section>' for s, _, b in pages)
    title = html.escape(config["title"][lang])
    words = UI[lang]
    return f"""<!doctype html>
<html lang="{lang}" dir="{'rtl' if lang in RTL else 'ltr'}">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<style>{STYLE}</style>
<header><h1>{title}</h1><input type="search" placeholder="{words['search']}" aria-label="{words['search']}"></header>
<div class="layout"><nav>
{nav}
</nav><main>
<p id="none" hidden>{words['none']}</p>
{body}
</main></div>
<script>{SCRIPT}</script>
"""


def build(folder, out):
    config = load(folder)
    pages = {lang: render(folder, config, lang) for lang in config["languages"]}
    (out / "open").mkdir(parents=True, exist_ok=True)
    for lang, text in pages.items():
        (out / f"{lang}.html").write_text(text, encoding="utf-8")
        # Opening a file with #anchor loses the anchor on some systems, so each screen gets a
        # tiny page of its own that the app opens instead.
        for screen in config["screens"]:
            (out / "open" / f"{lang}-{screen}.html").write_text(
                f'<!doctype html><meta charset="utf-8"><meta http-equiv="refresh" content="0; url=../{lang}.html#{screen}">',
                encoding="utf-8",
            )


def check(folder):
    config = load(folder)
    for lang in config["languages"]:
        render(folder, config, lang)
    wanted = {f"{s}.{lang}.md" for s in config["screens"] for lang in config["languages"]}
    extra = sorted(p.name for p in (folder / "pages").glob("*.md") if p.name not in wanted)
    if extra:
        fail(f"pages for no listed screen or language: {', '.join(extra)}")


def shots(folder):
    config = load(folder)
    recipe = config.get("shots")
    if not recipe:
        fail("help.toml has no [shots]")
    for lang in config["languages"]:
        target = folder / "shots" / lang
        target.mkdir(parents=True, exist_ok=True)
        for name, scene in recipe["scenes"].items():
            values = {"lang": lang, "scene": scene, "out": str((target / f"{name}.png").resolve())}
            command = [part.format(**values) for part in recipe["command"]]
            env = os.environ | {k: v.format(**values) for k, v in recipe.get("env", {}).items()}
            subprocess.run(command, cwd=folder, env=env, check=True, capture_output=True, timeout=120)
            if not (target / f"{name}.png").is_file():
                fail(f"the app wrote no screenshot for {lang}/{name}")


def main(argv):
    match argv:
        case ["build", folder, out]:
            build(Path(folder), Path(out))
        case ["check", folder]:
            check(Path(folder))
        case ["shots", folder]:
            shots(Path(folder))
        case _:
            sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
