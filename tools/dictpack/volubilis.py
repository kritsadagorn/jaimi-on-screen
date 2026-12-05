#!/usr/bin/env python3
"""VOLUBILIS Duo (Thai -> English) .xlsx -> TSV for `cargo run -p jaimi-dict --example build`.

Standard library only. Output columns: thai, romanization, part of speech, english, level, usage.

    python3 tools/dictpack/volubilis.py "VOLUBILIS Duo Max ENG.xlsx" > volubilis.tsv

VOLUBILIS is by Belisan, CC BY-SA 4.0: https://belisan-volubilis.blogspot.com/
"""
import re
import sys
import zipfile
import xml.etree.ElementTree as ET

NS = '{http://schemas.openxmlformats.org/spreadsheetml/2006/main}'
# THAIROM, EASYTHAI, THAIPHON, THA, ENG, TYPE, USAGE, SCIENT, DOM, CLASSIF, SYN, LEVEL
ROM, THA, ENG, TYPE, USAGE, LEVEL = 0, 3, 4, 5, 6, 11


def col(ref):
    n = 0
    for ch in re.match(r'[A-Z]+', ref).group(0):
        n = n * 26 + ord(ch) - 64
    return n - 1


def clean(s):
    return ' '.join((s or '').replace('\xa0', ' ').split())


def main(path):
    z = zipfile.ZipFile(path)
    shared = []
    for _, el in ET.iterparse(z.open('xl/sharedStrings.xml')):
        if el.tag == NS + 'si':
            shared.append(''.join(t.text or '' for t in el.iter(NS + 't')))
            el.clear()
    out = sys.stdout
    rows = kept = 0
    for _, el in ET.iterparse(z.open('xl/worksheets/sheet1.xml')):
        if el.tag != NS + 'row':
            continue
        rows += 1
        cells = {}
        for c in el.findall(NS + 'c'):
            v = c.find(NS + 'v')
            if v is not None:
                cells[col(c.get('r'))] = shared[int(v.text)] if c.get('t') == 's' else v.text
        el.clear()
        thai, eng = clean(cells.get(THA)), clean(cells.get(ENG))
        if rows <= 2 or not thai or not eng or not re.search('[฀-๿]', thai):
            continue  # title and header rows
        fields = [thai, clean(cells.get(ROM)), clean(cells.get(TYPE)), eng, clean(cells.get(LEVEL)), clean(cells.get(USAGE))]
        out.write('\t'.join(f.replace('\t', ' ') for f in fields) + '\n')
        kept += 1
    print(f'{kept} of {rows} rows', file=sys.stderr)


if __name__ == '__main__':
    main(sys.argv[1])
