#!/usr/bin/env python3
"""Собирает THIRD-PARTY-LICENSES.txt из самих пакетов: реестр cargo, документация Rust, lib/.
Запуск из корня: cargo fetch --locked, затем python3 gen/licenses.py. После смены Cargo.lock запускать заново."""
import glob, html, json, os, re, subprocess, sys
T = 'x86_64-pc-windows-gnu'; run = lambda *a: subprocess.run(a, check=True, capture_output=True, text=True).stdout
def tree(kind): return {tuple(l.replace(' (*)', '').replace(' (proc-macro)', '').split()[:2]) for l in run('cargo', 'tree', '--locked', '--target', T, '-e', kind, '--prefix', 'none', '--format', '{p}').splitlines() if l.strip()}
use, every = tree('normal'), tree('normal,build')
pk = sorted((p for p in json.loads(run('cargo', 'metadata', '--locked', '--filter-platform', T, '--format-version', '1'))['packages'] if (p['name'], 'v' + p['version']) in every and p['source']), key=lambda p: (p['name'], p['version']))
BAD = re.compile(r'(?<![A-Z])A?L?GPL'); NAME = re.compile(r'licen[sc]e|copying|copyright|notice', re.I)
def files(p):
    d = os.path.dirname(p['manifest_path']); c = [f for f in glob.glob(d + '/*') + glob.glob(d + '/[Ll][Ii][Cc][Ee][Nn]*/*') if os.path.isfile(f) and NAME.search(os.path.basename(f)) and not f.endswith(('.rs', '.py', '.toml'))]
    return sorted(set(c)) if c else []
texts = {}; missing = []; order = []
def add(who, text):
    text = text.replace('\r\n', '\n').strip('\n'); k = re.sub(r'\s+', ' ', text)
    if k not in texts: texts[k] = (text, []); order.append(k)
    if who not in texts[k][1]: texts[k][1].append(who)
for p in pk:
    who = f"{p['name']} {p['version']}"; lic = p['license'] or ''
    # При выборе из нескольких лицензий GPL не берётся никогда; если выбора нет, сборка файла останавливается.
    if BAD.search(lic) and ' OR ' not in lic: sys.exit(f'{who}: {lic} is not compatible with the terms of Space.pdf')
    f = files(p)
    if not f: missing.append((p, who))
    for x in f: add(who, open(x, encoding='utf-8', errors='replace').read())
# В пакете нет файла лицензии: текст берётся у соседа из того же репозитория, а если его нет, у пакета с той же лицензией.
STD = {'MPL-2.0': 'cssparser', 'MIT': None}
for p, who in missing:
    near = next((q for q in pk if files(q) and (q['repository'] == p['repository'] or q['name'] == STD.get(p['license']))), None)
    if near:
        for x in files(near): add(who, open(x, encoding='utf-8', errors='replace').read())
    else: add(who, open(f'lib/notices/{p["name"].split("-")[0]}-{p["license"]}.txt', encoding='utf-8').read())
own = [('PDFium 8216 and the parts inside it', 'Apache-2.0, BSD-3-Clause and others, all permissive', 'https://pdfium.googlesource.com/pdfium/', 'lib/pdfium-LICENSES.txt'),
    ('Onest typeface 2.001', 'OFL-1.1', 'https://github.com/simpals/onest', 'lib/Onest-LICENSE.txt'),
    ('Liberation fonts 2.1.5', 'OFL-1.1', 'https://github.com/liberationfonts/liberation-fonts', 'lib/Liberation-LICENSE.txt'),
    ('Microsoft WebView2 SDK 1.0.3800.47 (loader)', 'BSD-style', 'https://www.nuget.org/packages/Microsoft.Web.WebView2', 'lib/notices/webview2-loader.txt'),
    ('NSIS 3 (in the installer only)', 'zlib/libpng, LZMA module CPL-1.0 with an exception', 'https://nsis.sourceforge.io', 'lib/notices/nsis.txt'),
    ('mingw-w64 runtime', 'ZPL-2.1 and other permissive', 'https://www.mingw-w64.org', 'lib/notices/mingw-w64.txt'),
    ('libgcc', 'GPL-3.0-or-later WITH GCC-exception-3.1', 'https://gcc.gnu.org', 'lib/notices/gcc-runtime-exception.txt')]
# Стандартная библиотека Rust и то, что в неё встроено для Windows.
doc = run('rustc', '--print', 'sysroot').strip() + '/share/doc/rust/COPYRIGHT-library.html'; ver = run('rustc', '-V').split()[1]; std = []
page = open(doc, encoding='utf-8').read(); page = page[page.index('Out-of-tree dependencies</h2>'):]
IN = {'addr2line', 'adler2', 'cfg-if', 'compiler_builtins', 'foldhash', 'gimli', 'hashbrown', 'memchr', 'miniz_oxide', 'object', 'rustc-demangle', 'rustc-literal-escaper', 'windows-link', 'windows-sys', 'windows-targets', 'windows_x86_64_gnu'}
base = os.path.dirname(doc) + '/licenses/'
for part in page.split('<h3>')[1:]:
    m = re.match(r'\W*([\w.+-]+?)-(\d[^<]*)</h3>', html.unescape(part))
    if not m or m[1] not in IN: continue
    who = f'{m[1]} {m[2]} (in the Rust standard library)'; std.append((f'{m[1]} {m[2]}', html.unescape(re.search(r'License:</b>\s*([^<]*)', part)[1]).strip()))
    for x in re.findall(r'<pre>(.*?)</pre>', part, re.S): add(who, html.unescape(x))
own.append((f'Rust standard library {ver}', 'MIT OR Apache-2.0, Unicode-3.0 for its tables', 'https://github.com/rust-lang/rust', None))
for n in ('MIT.txt', 'Apache-2.0.txt', 'Unicode-3.0.txt'):
    if os.path.exists(base + n): add(f'Rust standard library {ver}', open(base + n, encoding='utf-8').read())
    else: print('no', n, os.listdir(base))
line = '=' * 100; mpl = ', '.join(f"{p['name']} {p['version']}" for p in pk if 'MPL' in (p['license'] or ''))
o = ['THIRD-PARTY COMPONENTS OF SPACE.PDF', '', 'These parts are made by other people and stay under their own licenses. The terms of Space.pdf', '(LICENSE.md, LICENSE.uk.md) do not restrict the rights those licenses give you.', '',
    f'MPL-2.0 components ({mpl}) are used', 'unmodified; their source code is available at the addresses below and on https://crates.io.', '',
    'The FreeType library inside PDFium is used under the FreeType License. This software is based in part on the work of the', 'Independent JPEG Group and of the FreeType Team (https://freetype.org).', '',
    'PDFium ships one notice file for all systems. Its sections android, cibw_musl and pbin_musl (libgcc and musl among them)', 'concern other systems and are not part of pdfium.dll here.', '',
    'libgcc is a runtime library of the compiler. Its exception allows programs built with GCC to be distributed under any terms.', '', 'Not Rust libraries:', '']
o += [f'  {n:<46} {l:<56} {u}' for n, l, u, _ in own] + ['', f'Built into the Rust standard library:', ''] + [f'  {n:<46} {l}' for n, l in std]
row = lambda p: f"  {p['name'] + ' ' + p['version']:<46} {p['license']:<56} {p['repository'] or 'https://crates.io/crates/' + p['name']}"
inn = [p for p in pk if (p['name'], 'v' + p['version']) in use]; o += ['', 'Rust libraries:', ''] + [row(p) for p in inn] + ['', 'Rust libraries used only while building:', ''] + [row(p) for p in pk if p not in inn] + ['']
for n, _, _, f in own:
    if f: add(n, open(f, encoding='utf-8', errors='replace').read())
for k in order: o += [line, 'Applies to: ' + ', '.join(texts[k][1]), line, '', texts[k][0], '']
open('THIRD-PARTY-LICENSES.txt', 'w', encoding='utf-8', newline='\n').write('\n'.join(o))
print(len(inn), 'libraries,', len(pk) - len(inn), 'build only,', len(std), 'in std,', len(order), 'texts; without own file:', [w for _, w in missing])
