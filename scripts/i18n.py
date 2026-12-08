#!/usr/bin/env python3
"""Gather Jaimi's texts into its translation catalogs.

Finds every `tr!("…")` in apps/desktop/src and `@tr("…")` in apps/desktop/ui, writes them to
apps/desktop/translations/jaimi.pot (the template), and brings each translations/<lang>/LC_MESSAGES/jaimi.po up
to date: new texts are added untranslated, texts no longer used move to the end as obsolete (#~), translations
are kept. Then fill in the empty msgstr lines (any text editor, or Poedit) and rebuild.

    python3 scripts/i18n.py              update every catalog
    python3 scripts/i18n.py --new de     start a catalog for German
    python3 scripts/i18n.py --check      only report what is missing (exit 1 if anything is)
"""
import os
import re
import sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'apps', 'desktop')
TRANSLATIONS = os.path.join(ROOT, 'translations')

def code_lines(text):
    return '\n'.join(l for l in text.split('\n') if not l.lstrip().startswith('//'))

def literals(text, marker):
    """The text of every marker"…" string literal, escapes resolved, also when rustfmt put the literal on the next
    line. The marker must start a word: the `tr!(` in `include_str!(` is not one."""
    out, i = [], 0
    while True:
        i = text.find(marker, i)
        if i < 0:
            return out
        starts_word = i == 0 or not (text[i - 1].isalnum() or text[i - 1] == '_')
        i += len(marker)
        while i < len(text) and text[i].isspace():
            i += 1
        if not starts_word or i >= len(text) or text[i] != '"':
            continue
        i += 1
        s, esc = [], False
        while i < len(text):
            c = text[i]
            i += 1
            if esc:
                s.append('\n' if c == 'n' else c)
                esc = False
            elif c == '\\':
                esc = True
            elif c == '"':
                break
            else:
                s.append(c)
        out.append(''.join(s))

def gather():
    found = {}  # msgid -> [files]
    for sub, ext, marker in (('src', '.rs', 'tr!('), ('ui', '.slint', '@tr(')):
        for dirpath, _, names in os.walk(os.path.join(ROOT, sub)):
            for n in sorted(names):
                if not n.endswith(ext):
                    continue
                path = os.path.join(dirpath, n)
                text = open(path, encoding='utf-8').read()
                if ext == '.rs':
                    text = text.split('#[cfg(test)]')[0]
                for m in literals(code_lines(text), marker):
                    found.setdefault(m, [])
                    rel = os.path.relpath(path, ROOT).replace(os.sep, '/')
                    if rel not in found[m]:
                        found[m].append(rel)
    return found

def quote(s):
    s = s.replace('\\', '\\\\').replace('"', '\\"').replace('\t', '\\t')
    if '\n' not in s:
        return '"' + s + '"'
    parts = s.split('\n')
    lines = [p + '\\n' for p in parts[:-1]] + ([parts[-1]] if parts[-1] else [])
    return '""\n' + '\n'.join('"' + l + '"' for l in lines)

def unquote(q):
    q = q.strip()
    if q.startswith('"') and q.endswith('"'):
        q = q[1:-1]
    out, esc = [], False
    for c in q:
        if esc:
            out.append({'n': '\n', 't': '\t'}.get(c, c))
            esc = False
        elif c == '\\':
            esc = True
        else:
            out.append(c)
    return ''.join(out)

def read_po(path):
    """{msgid: (msgstr, fuzzy)} and the header text."""
    entries, header = {}, ''
    msgid = msgstr = None
    part, fuzzy_next, fuzzy = None, False, False
    def flush():
        nonlocal header
        if msgid is None:
            return
        if msgid == '':
            header = msgstr or ''
        else:
            entries[msgid] = (msgstr or '', fuzzy)
    for line in open(path, encoding='utf-8').read().split('\n'):
        t = line.strip()
        if t.startswith('#~'):
            continue
        if t.startswith('msgid '):
            flush()
            msgid, msgstr, part = unquote(t[6:]), None, 'id'
            fuzzy, fuzzy_next = fuzzy_next, False
        elif t.startswith('msgstr '):
            msgstr, part = unquote(t[7:]), 'str'
        elif t.startswith('"'):
            if part == 'id':
                msgid += unquote(t)
            elif part == 'str':
                msgstr += unquote(t)
        else:
            if t.startswith('#,') and 'fuzzy' in t:
                fuzzy_next = True
            part = None
    flush()
    return entries, header

def header_for(lang):
    return ('Project-Id-Version: Jaimi\n'
            f'Language: {lang}\n'
            'MIME-Version: 1.0\n'
            'Content-Type: text/plain; charset=UTF-8\n'
            'Content-Transfer-Encoding: 8bit\n'
            'Plural-Forms: nplurals=1; plural=0;\n')

def write_po(path, header, found, entries, template=False):
    out = ['# Jaimi translations. Source texts are English; keep {} and {0} placeholders as they are.',
           'msgid ""', 'msgstr ' + quote(header), '']
    for msgid in sorted(found):
        out.append('#: ' + ' '.join(found[msgid]))
        s, fuzzy = ('', False) if template else entries.get(msgid, ('', False))
        if fuzzy:
            out.append('#, fuzzy')
        out.append('msgid ' + quote(msgid))
        out.append('msgstr ' + quote(s))
        out.append('')
    for msgid in sorted(set(entries) - set(found)):
        s = entries[msgid][0]
        if s:
            out.append('#~ msgid ' + quote(msgid).replace('\n', '\n#~ '))
            out.append('#~ msgstr ' + quote(s).replace('\n', '\n#~ '))
            out.append('')
    open(path, 'w', encoding='utf-8').write('\n'.join(out))

def catalogs():
    if not os.path.isdir(TRANSLATIONS):
        return []
    return sorted(d for d in os.listdir(TRANSLATIONS)
                  if os.path.isdir(os.path.join(TRANSLATIONS, d, 'LC_MESSAGES')))

def main():
    args = sys.argv[1:]
    found = gather()
    check = '--check' in args
    if '--new' in args:
        lang = args[args.index('--new') + 1]
        os.makedirs(os.path.join(TRANSLATIONS, lang, 'LC_MESSAGES'), exist_ok=True)
        path = os.path.join(TRANSLATIONS, lang, 'LC_MESSAGES', 'jaimi.po')
        if not os.path.exists(path):
            write_po(path, header_for(lang), found, {})
    if not check:
        os.makedirs(TRANSLATIONS, exist_ok=True)
        write_po(os.path.join(TRANSLATIONS, 'jaimi.pot'), header_for(''), found, {}, template=True)
    missing_total = 0
    for lang in catalogs():
        path = os.path.join(TRANSLATIONS, lang, 'LC_MESSAGES', 'jaimi.po')
        entries, header = read_po(path) if os.path.exists(path) else ({}, header_for(lang))
        if not check:
            write_po(path, header or header_for(lang), found, entries)
        missing = [m for m in found if not entries.get(m, ('', False))[0] or entries[m][1]]
        missing_total += len(missing)
        print(f'{lang}: {len(found) - len(missing)} of {len(found)} translated')
        for m in missing[:40]:
            print('   missing:', repr(m))
    if check and missing_total:
        sys.exit(1)

if __name__ == '__main__':
    main()
