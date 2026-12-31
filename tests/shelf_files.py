"""Photos, a video, books and a comic for the tests of the apps, made here. All names are invented. Needs ffmpeg."""
import zipfile
from library_api_test import ff
from library_music_test import folder as music


def pdf(pages):
    """A PDF with a word on each page."""
    l = [b'<</Type/Catalog/Pages 2 0 R>>', b'<</Type/Pages/Kids[' + b' '.join(b'%d 0 R' % (4 + 2 * n) for n in range(pages)) + b']/Count %d>>' % pages, b'<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>']
    for n in range(pages):
        draw = b'0 0 0 rg 20 20 60 60 re f BT /F1 24 Tf 20 150 Td (Page %d) Tj ET' % (n + 1)
        l += [b'<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 300]/Contents %d 0 R/Resources<</Font<</F1 3 0 R>>>>>>' % (5 + 2 * n), b'<</Length %d>>stream\n%s\nendstream' % (len(draw), draw)]
    o, at = b'%PDF-1.4\n', []
    for n, x in enumerate(l): at.append(len(o)); o += b'%d 0 obj%sendobj\n' % (n + 1, x)
    return o + b'xref\n0 %d\n0000000000 65535 f \n' % (len(l) + 1) + b''.join(b'%010d 00000 n \n' % a for a in at) + b'trailer<</Size %d/Root 1 0 R>>\nstartxref\n%d\n%%%%EOF' % (len(l) + 1, len(o))


def folder(at):
    music(at)
    p = at / 'photos'
    ff('-f', 'lavfi', '-i', 'testsrc=s=300x500:d=1', '-frames:v', '1', str(p / 'Summer/IMG_20210703_120000.jpg'))
    ff('-f', 'lavfi', '-i', 'testsrc=s=320x240:d=2', '-pix_fmt', 'yuv420p', str(p / 'Summer/VID_20210704_101500.mp4'))
    b = at / 'books'; pics = at / 'pages'; pics.mkdir()
    for n in (1, 2, 3): ff('-f', 'lavfi', '-i', f'color=c={("red", "green", "blue")[n - 1]}:s=200x300:d=1', '-frames:v', '1', str(pics / f'p{n}.png'))
    with zipfile.ZipFile(b / 'Paper Boats.epub', 'w') as z:
        z.writestr('mimetype', 'application/epub+zip')
        z.writestr('META-INF/container.xml', '<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="o/a.opf"/></rootfiles></container>')
        z.writestr('o/a.opf', '<package xmlns="http://www.idpf.org/2007/opf"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Paper Boats</dc:title><dc:creator>Ann Ode</dc:creator></metadata><manifest>'
            '<item id="n" href="n.xhtml" properties="nav" media-type="application/xhtml+xml"/><item id="a" href="a.xhtml" media-type="application/xhtml+xml"/><item id="b" href="b.xhtml" media-type="application/xhtml+xml"/><item id="p" href="p1.png" media-type="image/png"/></manifest><spine><itemref idref="a"/><itemref idref="b"/></spine></package>')
        z.writestr('o/n.xhtml', '<html xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol><li><a href="a.xhtml#one">One</a></li><li><a href="b.xhtml">Two</a></li></ol></nav></body></html>')
        z.writestr('o/a.xhtml', '<html><body><h1 id="one">One</h1><p>A boat of <i>paper</i> sails.</p><img src="p1.png"/>' + '<p>The water was calm, and nobody spoke for a while.</p>' * 60 + '</body></html>')
        z.writestr('o/b.xhtml', '<html><body><h1>Two</h1><p>Then came the rain.</p></body></html>')
        z.write(pics / 'p1.png', 'o/p1.png')
    with zipfile.ZipFile(b / 'The Fox.cbz', 'w') as z:
        for n in (1, 2, 3): z.write(pics / f'p{n}.png', f'p{n}.png')
    (b / 'Harbour Plans.pdf').write_bytes(pdf(3))
