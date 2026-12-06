"""Collect HTTP/TLS dependency notices from the target-specific Cargo graph."""
import json
import subprocess
import sys
from pathlib import Path

graph = json.loads(subprocess.check_output([
    'cargo', 'metadata', '--locked', '--format-version=1', '--filter-platform', sys.argv[1]
]))
packages = {p['id']: p for p in graph['packages']}
nodes = {n['id']: n for n in graph['resolve']['nodes']}
host = next(p for p in packages.values() if p['name'] == 'player-host-desktop')
pending = [d['pkg'] for d in nodes[host['id']]['deps'] if d['name'] == 'reqwest']
seen = set()
while pending:
    package = pending.pop()
    if package not in seen:
        seen.add(package)
        pending.extend(d['pkg'] for d in nodes[package]['deps'] if any(k['kind'] is None for k in d['dep_kinds']))
with Path(sys.argv[2]).open('w', encoding='utf-8', newline='\n') as output:
    for package in sorted((packages[k] for k in seen), key=lambda p: (p['name'], p['version'])):
        print(f"{package['name']} {package['version']} ({package['license'] or 'see license file'})", file=output)
        root = Path(package['manifest_path']).parent
        files = {p for p in root.iterdir() if p.is_file() and p.name.upper().startswith(('LICENSE', 'LICENCE', 'COPYING', 'NOTICE'))}
        if package['license_file']:
            files.add(root / package['license_file'])
        for path in sorted(files):
            print(path.read_text(encoding='utf-8', errors='replace'), file=output)
        print(file=output)
