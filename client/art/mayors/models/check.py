"""Check each GLB has just its own geometry and the expected swap points."""
import json
import struct
from pathlib import Path

for style in ['Coils', 'Waves', 'Bob']:
    blob = Path(__file__).with_name(style + '.glb').read_bytes()
    magic, version, size, length = struct.unpack_from('<4sIII', blob)
    assert magic == b'glTF' and version == 2 and size == len(blob)
    scene = json.loads(blob[20:20+length])
    groups = {node['name'].split('.')[0] for node in scene['nodes'] if node.get('children')}
    assert {'Uniform', 'Head', 'Expression', 'Hair • ' + style} <= groups
    assert ('Mustache' in groups and 'Beard' in groups) == (style == 'Waves')
    assert ('Spectacles' in groups) == (style == 'Bob')
    assert ('Hoops' in groups) == (style == 'Coils')
    assert style + ' nation' in {m['name'] for m in scene['materials']}
    count = sum(scene['accessors'][prim['indices']]['count'] // 3
                for mesh in scene['meshes'] for prim in mesh['primitives'])
    print(style, count, sorted(groups))
