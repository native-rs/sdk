"""Regenerate the Win32 installer masks offline from the bundled native. Design signs.

The existing icon exports include a background square; the confirmation design uses
only their glyph. This development tool needs cairosvg and Pillow, not a build/runtime
dependency. Do not hand-paint substitute app icons.
Usage: python scripts/render-setup-marks.py
"""
from io import BytesIO
from pathlib import Path
import xml.etree.ElementTree as ET

import cairosvg
from PIL import Image

ASSETS = Path(__file__).resolve().parents[1] / 'crates/native-setup/assets'
SVG = 'http://www.w3.org/2000/svg'
ET.register_namespace('', SVG)
BARE_NATIVE = (
    '<rect x="3" y="5.2" width="13" height="5.6" rx="2.8"/>'
    '<rect x="8" y="13.2" width="13" height="5.6" rx="2.8"/>'
    '<circle cx="4.4" cy="16" r="2.2"/>'
)

def glyph(source):
    if source is None:
        return BARE_NATIVE
    element = ET.parse(source).getroot().find(f'{{{SVG}}}g')
    if element is None:
        raise ValueError(f'No bare mark in {source}')
    for child in element:
        if child.get('fill') not in (None, 'none'):
            child.set('fill', 'black')
        if child.get('stroke') not in (None, 'none'):
            child.set('stroke', 'black')
    return ''.join(ET.tostring(child, encoding='unicode') for child in element)

def main():
    directory = ASSETS / 'marks'
    directory.mkdir(exist_ok=True)
    inputs = {path.stem.removesuffix('-light'): path for path in (ASSETS / 'apps').glob('*-light.svg')}
    inputs['native'] = None
    for name, source in sorted(inputs.items()):
        xml = f'<svg xmlns="{SVG}" viewBox="0 0 24 24">{glyph(source)}</svg>'
        png = cairosvg.svg2png(bytestring=xml.encode(), output_width=128, output_height=128)
        mask = Image.open(BytesIO(png)).convert('RGBA').getchannel('A').resize((64, 64), Image.Resampling.LANCZOS)
        assert mask.getbbox() and mask.getextrema() == (0, 255), name
        (directory / f'{name}.mask').write_bytes(mask.tobytes())

if __name__ == '__main__':
    main()

