"""Export Ritual's handwritten Little r. Run from the repository after npm ci."""
from pathlib import Path
import struct
import subprocess
import tempfile
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
ICONS = ROOT / "src-tauri/icons"
MASTER = ET.parse(ROOT / "src/assets/little-r.svg")
INK = MASTER.find(".//*[@id='ink']").get("d")
MARKER = MASTER.find(".//*[@id='marker']").attrib


def render(directory, name, contents, sizes):
    svg = directory / f"{name}.svg"
    svg.write_text(f'<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 64 64">{contents}</svg>')
    output = directory / name
    command = ["node", str(ROOT / "node_modules/@tauri-apps/cli/tauri.js"), "icon", str(svg), "-o", str(output)]
    for size in sizes:
        command += ["-p", str(size)]
    subprocess.run(command, check=True)
    return {size: (output / f"{size}x{size}.png").read_bytes() for size in sizes}


def tile(small):
    scale = .192 if small else .176
    return f'''<rect x="3" y="3" width="58" height="58" rx="13.6" fill="#fcf6ed"/>
    <g transform="translate(32 32) scale({scale}) translate(-186 -164)">
      <path fill="{MARKER['fill']}" d="{MARKER['d']}"/>
      <path fill="#172746" d="{INK}"/>
    </g>'''


with tempfile.TemporaryDirectory() as temp:
    directory = Path(temp)
    images = render(directory, "tile", tile(False), [64, 128, 256, 512, 1024])
    images.update(render(directory, "small", tile(True), [16, 32, 48]))
    (ICONS / "icon.png").write_bytes(images[1024])
    template = render(directory, "template", f'<path fill="black" transform="translate(32 32) scale(.236) translate(-186 -180)" d="{INK}"/>', [44])
    (ICONS / "menu-template.png").write_bytes(template[44])
    representations = {"icp4":16,"icp5":32,"icp6":64,"ic07":128,"ic08":256,"ic09":512,"ic10":1024,
                       "ic11":32,"ic12":64,"ic13":256,"ic14":512}
    chunks = b"".join(key.encode()+struct.pack(">I", len(images[n])+8)+images[n] for key,n in representations.items())
    (ICONS / "icon.icns").write_bytes(b"icns"+struct.pack(">I",len(chunks)+8)+chunks)
    sizes = [16,32,48,64,128,256]
    offset = 6+16*len(sizes)
    entries = bytearray()
    for n in sizes:
        entries.extend(struct.pack("<BBBBHHII",n%256,n%256,0,0,1,32,len(images[n]),offset))
        offset += len(images[n])
    (ICONS / "icon.ico").write_bytes(struct.pack("<HHH",0,1,len(sizes))+entries+b"".join(images[n] for n in sizes))
