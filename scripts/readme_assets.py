#!/usr/bin/env python3
"""Draw the pictures the READMEs use, from the app itself, so they stay in step with it.

    python3 scripts/readme_assets.py              icons and screens (builds the app, then runs `jaimi --snap`)
    python3 scripts/readme_assets.py --icons      icons only
    python3 scripts/readme_assets.py --perf       the performance pictures only

Icons: Jaimi's own 12x12 pixel icons (apps/desktop/src/icons.rs), plus a few drawn below for the README only, as
round SVG badges in assets/readme/icons/. Screens: picked from `jaimi --snap` in English and Thai, into
assets/readme/en/ and assets/readme/th/. Performance: the measured numbers below (README, "Performance") drawn as
stat tiles and a bar chart, perf-tiles.svg and perf-memory.svg in the same two folders.
"""
import os
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
OUT = os.path.join(ROOT, 'assets', 'readme')

# only in the README (the app has no use for them)
EXTRA = {
    'moon': [
        '............',
        '...##.......',
        '..##........',
        '.###........',
        '.###........',
        '.###........',
        '.####.......',
        '.#####......',
        '.##########.',
        '..########..',
        '...######...',
        '............',
    ],
    'house': [
        '............',
        '.....##.....',
        '....####....',
        '...##..##...',
        '..##....##..',
        '.##......##.',
        '..#......#..',
        '..#..##..#..',
        '..#..##..#..',
        '..#..##..#..',
        '..########..',
        '............',
    ],
}

# (icon, style): the four ideas Jaimi is built on are pink, the features dark
ICONS = [
    ('leaf', 'pink'), ('lock', 'pink'), ('moon', 'pink'), ('house', 'pink'),
    ('ask', 'dark'), ('mic', 'dark'), ('dict', 'dark'), ('speak', 'dark'), ('swap', 'dark'), ('time', 'dark'),
    ('bell', 'dark'), ('note', 'dark'), ('grid', 'dark'), ('heart', 'dark'), ('spark', 'dark'), ('gear', 'dark'),
    ('wand', 'dark'), ('music', 'dark'),
]
STYLES = {'pink': ('#f5bec8', '#2a1a20'), 'dark': ('#2b2930', '#ffffff')}

# (from `jaimi --snap`, saved as)
SCREENS = [('stage-dial.png', 'dial.png'), ('panel-ask.png', 'ask.png'), ('panel-listening.png', 'voice.png'),
           ('panel-tools.png', 'tools.png')]


def app_icons():
    src = open(os.path.join(ROOT, 'apps', 'desktop', 'src', 'icons.rs'), encoding='utf-8').read()
    icons = {}
    for name, body in re.findall(r'\(\s*"(\w+)",\s*\[(.*?)\]\s*,?\s*\)', src, re.S):
        rows = re.findall(r'"([.#]{12})"', body)
        if len(rows) == 12:
            icons[name] = rows
    return icons


def svg(rows, style):
    ground, ink = STYLES[style]
    # each run of pixels in a row is one rectangle; 2 units a pixel, the 24-unit icon centered in a 40-unit circle
    d = []
    for y, row in enumerate(rows):
        for m in re.finditer(r'#+', row):
            d.append(f'M{8 + 2 * m.start()} {8 + 2 * y}h{2 * len(m.group())}v2h-{2 * len(m.group())}z')
    return ('<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40" viewBox="0 0 40 40">'
            f'<circle cx="20" cy="20" r="20" fill="{ground}"/>'
            f'<path fill="{ink}" shape-rendering="crispEdges" d="{"".join(d)}"/></svg>\n')


def icons():
    known = {**app_icons(), **EXTRA}
    folder = os.path.join(OUT, 'icons')
    os.makedirs(folder, exist_ok=True)
    for name, style in ICONS:
        with open(os.path.join(folder, name + '.svg'), 'w', encoding='utf-8') as f:
            f.write(svg(known[name], style))
    print(f'{len(ICONS)} icons in {os.path.relpath(folder, ROOT)}')


def screens():
    subprocess.run(['cargo', 'build', '--release', '-p', 'jaimi'], cwd=ROOT, check=True)
    exe = os.path.join(ROOT, 'target', 'release', 'jaimi')
    for lang in ('en', 'th'):
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run([exe, '--snap', tmp], cwd=ROOT, check=True, env={**os.environ, 'JAIMI_LANG': lang})
            folder = os.path.join(OUT, lang)
            os.makedirs(folder, exist_ok=True)
            for shot, name in SCREENS:
                shutil.copyfile(os.path.join(tmp, shot), os.path.join(folder, name))
        print(f'{len(SCREENS)} screens in {os.path.relpath(folder, ROOT)}')


# Measured on the laptop the README names (Ryzen 5 4600HS, 24 GB, Windows 11); README "Performance" says how.
# Memory: peak while in use, in MB. When you measure again, change them here and in both READMEs.
MEMORY = [('itself', 17), ('voice', 306), ('speak', 501), ('q08', 884), ('q2', 1927), ('typhoon', 4703)]
TILES = [('idle_mem', '17 MB'), ('idle_cpu', '0.05%'), ('size', '11 MB'), ('asr', '20×')]

TEXT = {
    'en': {
        'idle_mem': ('Memory, idle', 'jaimi.exe on Windows 11'),
        'idle_cpu': ('Processor, idle', 'of one core'),
        'size': ('The whole app', 'one .exe file'),
        'asr': ('Voice typing', 'faster than you speak'),
        'title': 'Memory while in use',
        'sub': 'Only Jaimi itself stays in memory. The rest load when you use them and are let go minutes later.',
        'always': 'Always running',
        'when': 'Only while you use it',
        'itself': 'Jaimi itself, idle',
        'voice': 'Voice typing (Thai)',
        'speak': "Jaimi's own voices",
        'q08': 'AI on this computer: Qwen3.5 0.8B',
        'q2': 'AI on this computer: Qwen3.5 2B',
        'typhoon': 'AI on this computer: Typhoon 2.5 4B',
        'foot': 'Peak memory, Ryzen 5 4600HS laptop. The AI rows include the model file the system keeps cached.',
    },
    'th': {
        'idle_mem': ('หน่วยความจำตอนว่าง', 'jaimi.exe บน Windows 11'),
        'idle_cpu': ('ซีพียูตอนว่าง', 'ของหนึ่งคอร์'),
        'size': ('ทั้งแอป', 'ไฟล์ .exe ไฟล์เดียว'),
        'asr': ('พิมพ์ด้วยเสียง', 'เร็วกว่าเวลาที่พูด'),
        'title': 'หน่วยความจำที่ใช้ตอนทำงาน',
        'sub': 'มีแค่ไจ๋มิเองที่อยู่ในหน่วยความจำตลอด ส่วนอื่นโหลดตอนใช้ แล้วคืนหน่วยความจำเมื่อเลิกใช้ได้สักพัก',
        'always': 'ทำงานตลอด',
        'when': 'เฉพาะตอนใช้',
        'itself': 'ไจ๋มิเอง ตอนว่าง',
        'voice': 'พิมพ์ด้วยเสียง (ไทย)',
        'speak': 'เสียงของไจ๋มิเอง',
        'q08': 'AI ในเครื่อง: Qwen3.5 0.8B',
        'q2': 'AI ในเครื่อง: Qwen3.5 2B',
        'typhoon': 'AI ในเครื่อง: Typhoon 2.5 4B',
        'foot': 'หน่วยความจำสูงสุด วัดบนโน้ตบุ๊ก Ryzen 5 4600HS แถว AI นับไฟล์โมเดลที่ระบบเก็บไว้ในแคชด้วย',
    },
}

# the app's dark card and text inks; the bar pink is a deeper step of Jaimi's pink that keeps 4.8:1 on the card
CARD, EDGE, INK, MUTED, ACCENT, REST = '#2b2930', '#3f3b45', '#f7f0f3', '#a99fa6', '#d9778f', '#857d86'
FONT = "'Segoe UI', 'Leelawadee UI', -apple-system, BlinkMacSystemFont, 'Helvetica Neue', Arial, 'Noto Sans Thai', sans-serif"


def esc(s):
    return s.replace('&', '&amp;').replace('<', '&lt;').replace('>', '&gt;')


def tiles_svg(t):
    w, h, gap = 1000, 168, 16
    tw = (w - 3 * gap) / 4
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="{FONT}">']
    for i, (key, value) in enumerate(TILES):
        x = i * (tw + gap)
        label, note = t[key]
        out.append(f'<rect x="{x + 1.5:.1f}" y="1.5" width="{tw - 3:.1f}" height="{h - 3}" rx="22" fill="{CARD}" stroke="{EDGE}" stroke-width="3"/>')
        out.append(f'<rect x="{x + 26:.1f}" y="31" width="10" height="10" fill="{ACCENT}"/>')
        out.append(f'<text x="{x + 46:.1f}" y="41" font-size="17" fill="{MUTED}">{esc(label)}</text>')
        out.append(f'<text x="{x + 24:.1f}" y="104" font-size="48" font-weight="600" fill="{INK}">{esc(value)}</text>')
        out.append(f'<text x="{x + 26:.1f}" y="140" font-size="16" fill="{MUTED}">{esc(note)}</text>')
    out.append('</svg>\n')
    return '\n'.join(out)


def memory_svg(t):
    w, top, row = 1000, 150, 46
    h = top + row * len(MEMORY) + 56
    x0, x1 = 372, w - 120
    most = max(v for _, v in MEMORY)
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="{FONT}">',
           f'<rect x="1.5" y="1.5" width="{w - 3}" height="{h - 3}" rx="26" fill="{CARD}" stroke="{EDGE}" stroke-width="3"/>',
           f'<text x="32" y="50" font-size="24" font-weight="600" fill="{INK}">{esc(t["title"])}</text>',
           f'<text x="32" y="80" font-size="16" fill="{MUTED}">{esc(t["sub"])}</text>',
           f'<rect x="32" y="103" width="14" height="14" rx="3" fill="{ACCENT}"/>',
           f'<text x="54" y="115" font-size="15" fill="{MUTED}">{esc(t["always"])}</text>',
           f'<rect x="220" y="103" width="14" height="14" rx="3" fill="{REST}"/>',
           f'<text x="242" y="115" font-size="15" fill="{MUTED}">{esc(t["when"])}</text>']
    # a faint line where every bar starts
    out.append(f'<line x1="{x0}" y1="{top}" x2="{x0}" y2="{top + row * len(MEMORY) - 14}" stroke="{EDGE}" stroke-width="2"/>')
    for i, (key, mb) in enumerate(MEMORY):
        y = top + i * row
        bw = max(4, (x1 - x0) * mb / most)
        fill = ACCENT if key == 'itself' else REST
        value = f'{mb} MB' if mb < 100 else f'{mb / 1000:.1f} GB'
        out.append(f'<text x="32" y="{y + 21}" font-size="17" fill="{INK}">{esc(t[key])}</text>')
        out.append(f'<rect x="{x0}" y="{y + 4}" width="{bw:.1f}" height="22" rx="4" fill="{fill}"/>')
        out.append(f'<text x="{x0 + bw + 12:.1f}" y="{y + 21}" font-size="17" font-weight="600" fill="{INK}">{value}</text>')
    out.append(f'<text x="32" y="{h - 26}" font-size="14" fill="{MUTED}">{esc(t["foot"])}</text>')
    out.append('</svg>\n')
    return '\n'.join(out)


def perf():
    for lang, t in TEXT.items():
        folder = os.path.join(OUT, lang)
        os.makedirs(folder, exist_ok=True)
        for name, body in (('perf-tiles.svg', tiles_svg(t)), ('perf-memory.svg', memory_svg(t))):
            with open(os.path.join(folder, name), 'w', encoding='utf-8') as f:
                f.write(body)
    print(f'performance pictures in {os.path.relpath(OUT, ROOT)}/en and /th')


if __name__ == '__main__':
    if '--perf' in sys.argv:
        perf()
        sys.exit()
    icons()
    perf()
    if '--icons' not in sys.argv:
        screens()
