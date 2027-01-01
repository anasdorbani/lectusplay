"""Folders for the test of music, photos and books on the TV: those of library_music_test.py, with more photos and a book that has something to read."""
import pathlib
import subprocess
import sys
import zipfile

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import library_music_test as m

at = pathlib.Path(sys.argv[1])
at.mkdir()
m.folder(at)
for n, (size, color) in enumerate([('1200x800', 'steelblue'), ('800x1200', 'darkolivegreen'), ('1600x900', 'peru'), ('1000x1000', 'slategray'), ('1200x800', 'indianred'), ('1500x1000', 'teal'), ('900x1200', 'goldenrod')]):
    subprocess.run(['ffmpeg', '-v', 'error', '-f', 'lavfi', '-i', f'gradients=s={size}:c0={color}:c1=black:d=1', '-frames:v', '1', str(at / f'photos/Summer/2024-07-{12 + n // 4:02} 10.0{n}.00.jpg')], check=True)
parts = [('One', 40), ('Two', 30)]
text = 'The road went on between the hills, and nobody had walked there for a long time. '
with zipfile.ZipFile(at / 'books/Paper Boats.epub', 'w') as z:
    z.writestr('mimetype', 'application/epub+zip')
    z.writestr('META-INF/container.xml', '<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="a.opf" media-type="application/oebps-package+xml"/></rootfiles></container>')
    z.writestr('a.opf', '<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Paper Boats</dc:title><dc:creator>Ann Ode</dc:creator><dc:description>Two children and a river.</dc:description></metadata><manifest>'
               + '<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>' + ''.join(f'<item id="c{i}" href="c{i}.xhtml" media-type="application/xhtml+xml"/>' for i in range(2)) + '</manifest><spine>' + ''.join(f'<itemref idref="c{i}"/>' for i in range(2)) + '</spine></package>')
    z.writestr('nav.xhtml', '<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol>' + ''.join(f'<li><a href="c{i}.xhtml">Chapter {n}</a></li>' for i, (n, _) in enumerate(parts)) + '</ol></nav></body></html>')
    for i, (n, k) in enumerate(parts):
        z.writestr(f'c{i}.xhtml', f'<html xmlns="http://www.w3.org/1999/xhtml"><head><title>{n}</title></head><body><h1>Chapter {n}</h1>' + ''.join(f'<p>{j + 1}. {text * (2 + j % 3)}<i>So it was.</i></p>' for j in range(k)) + '</body></html>')
