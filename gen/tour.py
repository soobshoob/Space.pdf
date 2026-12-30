#!/usr/bin/env python3
"""Рисует тестовый документ для знакомства с программой: samples/tour-uk.pdf и samples/tour-en.pdf.
Абзац для правки стоит на 4-й странице в рамке BOX: те же числа записаны в ui/tour.js. Нужен reportlab."""
import os
from reportlab.pdfgen import canvas
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.lib.colors import HexColor as C
R = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
for n in ('r', 'b'): pdfmetrics.registerFont(TTFont('S' + n, f'{R}/gen/fonts/sans-{n}.ttf'))
W, H, L, M = 595, 842, 72, 451; INK, SOFT = C('#17191b'), C('#6b7075'); HUE = ['#7a5cff', '#2f7de1', '#12a594', '#e5733a', '#d6457a', '#7a5cff']
UK = ('Тестовий документ', 'Знайомство', [
 ('Документ, а не програма', ['Space.pdf зроблено так, щоб ви бачили документ, а не інтерфейс. Панелі тихі, сторінки лежать на суцільному полотні, а всі дії чекають в одному місці.', 'Це тестовий файл. Його можна гортати, малювати на ньому й правити текст: ваші власні документи від цього не зміняться.'], ['Ctrl Shift P|усі команди', 'Ctrl O|відкрити файл', 'Ctrl F|знайти в тексті']),
 ('Сторінки так, як зручно', ['Довгий звіт зручно читати стовпчиком. Креслення легше порівнювати рядами, коли видно кілька аркушів одразу.', 'Коли сторінки злиті, текст тече без перерв. Коли розділені, видно межі кожного аркуша. Перемикається це в налаштуваннях угорі праворуч.'], ['Ctrl 0|за шириною', 'Ctrl 9|сторінка цілком', 'Ctrl + колесо|масштаб']),
 ('Швидкий перехід', ['Лінійка збоку показує весь документ. Довгі риски позначають розділи, найдовша показує, де ви зараз.', 'Клацніть по лінійці, і програма перенесе вас туди. Повернутися назад можна клавішами Alt і стрілка вліво.'], ['Ctrl G|перейти на сторінку', 'Alt ←|назад', 'Ctrl End|остання сторінка']),
 ('Правка тексту', None, ['Esc|завершити правку', 'Ctrl Z|скасувати', 'Ctrl S|зберегти']),
 ('Позначки та підпис', ['Маркером виділяють важливе, ручкою малюють, коментар лишають збоку від тексту. Підпис достатньо намалювати один раз.', 'Усі позначки є звичайними анотаціями PDF, тому їх побачать і в інших програмах.'], ['Delete|прибрати позначку', 'Ctrl Y|повторити']),
 ('Бібліотека на полицях', ['Кожна папка на диску стає полицею. PDF стоять у регістраторах, Word у картонних папках, Excel у книгах обліку, презентації на пружині, а 3D-моделі дисками.', 'Документ відкриється там, де ви його залишили.'], ['F11|на весь екран', 'Ctrl P|друк'])],
 'Цей документ відкрився швидко, і так само швидко в ньому можна виправити слово. Рядки абзацу перенесуться самі, а шрифт лишиться таким, як був у документі.', 'Спробуйте на цьому абзаці')
EN = ('Test document', 'Tour', [
 ('The document, not the program', ['Space.pdf is made so that you see the document and not the interface. Panels are quiet, pages lie on one continuous canvas, and every action waits in one place.', 'This is a test file. Scroll it, draw on it, change its text: your own documents stay as they are.'], ['Ctrl Shift P|all commands', 'Ctrl O|open a file', 'Ctrl F|find in text']),
 ('Pages the way you like', ['A long report reads well as a column. Drawings are easier to compare in rows, with several sheets in view at once.', 'Joined pages let the text flow without breaks. Separate pages show where each sheet ends. You can switch this in the settings at the top right.'], ['Ctrl 0|fit width', 'Ctrl 9|whole page', 'Ctrl + wheel|zoom']),
 ('Getting around fast', ['The ruler at the side shows the whole document. Long marks are sections, the longest one is where you are now.', 'Click the ruler and the program takes you there. Alt and the left arrow bring you back.'], ['Ctrl G|go to page', 'Alt ←|back', 'Ctrl End|last page']),
 ('Changing text', None, ['Esc|finish editing', 'Ctrl Z|undo', 'Ctrl S|save']),
 ('Marks and signature', ['Highlight what matters, draw with the pen, leave a comment beside the text. Draw your signature once and use it again.', 'Every mark is an ordinary PDF annotation, so other programs show it too.'], ['Delete|remove a mark', 'Ctrl Y|redo']),
 ('A library on shelves', ['Each folder on disk becomes a shelf. PDFs are ring binders, Word files card folders, workbooks ledgers, presentations spiral-bound, and 3D models are discs.', 'A document opens where you left it.'], ['F11|full screen', 'Ctrl P|print'])],
 'This document opened fast, and changing a word in it is just as fast. The lines of the paragraph wrap by themselves, and the font stays the one the document had.', 'Try it on this paragraph')
def wrap(s, f, z, w):
    o, l = [], ''
    for x in s.split():
        n = (l + ' ' + x).strip()
        if pdfmetrics.stringWidth(n, f, z) > w: o.append(l); l = x
        else: l = n
    return o + [l]
def para(c, y, s, z=13, lead=20, f='Sr', col=INK, w=M):
    c.setFillColor(col); c.setFont(f, z)
    for l in wrap(s, f, z, w): c.drawString(L, H - y, l); y += lead
    return y
def art(c, i, y):
    """Простой рисунок к теме страницы: прямоугольники-листы и линии."""
    h = C(HUE[i]); x0 = L; c.setLineWidth(1.4)
    def sheet(x, yy, w, hh, on=False):
        c.setFillColor(h if on else C('#ffffff')); c.setStrokeColor(h); c.roundRect(x, H - yy - hh, w, hh, 5, 1, 1); c.setStrokeColor(C('#ffffff') if on else C('#c9ccd0'))
        for k in range(1, int(hh // 11)): c.line(x + 8, H - yy - k * 11, x + w - (8 if k % 3 else w * .4), H - yy - k * 11)
    if i == 0: sheet(x0, y, 110, 150, True); sheet(x0 + 126, y, 110, 150); sheet(x0 + 252, y, 110, 150)
    if i == 1: [sheet(x0 + k * 74, y, 62, 84, k == 2) for k in range(6)]
    if i == 2:
        c.setStrokeColor(C('#c9ccd0'))
        for k in range(46): c.line(x0 + k * 10, H - y - 60, x0 + k * 10, H - y - 60 + (22 if k % 9 == 0 else 10))
        c.setStrokeColor(h); c.setLineWidth(3); c.line(x0 + 200, H - y - 60, x0 + 200, H - y - 16)
    if i == 4:
        c.setFillColor(C('#ffe14d')); c.rect(x0, H - y - 26, 210, 18, 0, 1); c.setStrokeColor(h); c.setLineWidth(2.4); p = c.beginPath(); p.moveTo(x0 + 250, H - y - 30); p.curveTo(x0 + 280, H - y + 30, x0 + 300, H - y - 70, x0 + 330, H - y - 14); p.curveTo(x0 + 350, H - y + 20, x0 + 370, H - y - 50, x0 + 420, H - y - 20); c.drawPath(p)
    if i == 5:
        for k, w in enumerate((40, 30, 52, 26, 44, 34)): c.setFillColor(C(HUE[k])); c.roundRect(x0 + sum((40, 30, 52, 26, 44, 34)[:k]) + k * 4, H - y - 120, w, 120 - k % 3 * 14, 3, 0, 1)
        c.setFillColor(C('#d9dbde')); c.rect(x0, H - y - 128, M, 8, 0, 1)
for lang, (sub, title, pages, edit, tip) in (('uk', UK), ('en', EN)):
    c = canvas.Canvas(f'{R}/samples/tour-{lang}.pdf', (W, H), invariant=1); c.setTitle('Space.pdf: ' + title); c.setAuthor('Space.pdf')
    for i, (head, body, keys) in enumerate(pages):
        c.bookmarkPage(f'p{i}'); c.addOutlineEntry(head, f'p{i}', 0)
        c.setFillColor(C(HUE[i])); c.roundRect(L, H - 78, 36, 6, 3, 0, 1); para(c, 104, 'Space.pdf. ' + sub, 11, 14, col=SOFT); y = para(c, 146, head, 27, 32, 'Sb') + 14
        if body:
            for s in body: y = para(c, y, s) + 12
            y = max(y, 330)
        else: para(c, 196, tip, 11, 14, col=C(HUE[i])); para(c, 232, edit, 16, 25); y = 372
        art(c, i, y + 6); y += 190
        for k in keys:
            a, b = k.split('|'); w = pdfmetrics.stringWidth(a, 'Sb', 11) + 18; c.setFillColor(C('#eceef0')); c.roundRect(L, H - y - 7, w, 22, 6, 0, 1); c.setFillColor(INK); c.setFont('Sb', 11); c.drawString(L + 9, H - y, a); c.setFont('Sr', 13); c.drawString(L + 130, H - y, b); y += 32
        c.setFillColor(SOFT); c.setFont('Sr', 10); c.drawRightString(L + M, 44, str(i + 1)); c.showPage()
    c.save()
