"""Print the libGame addresses of the ports a commit (or range) added, for LCS_RS_OFF.

Usage: python tools/ports_of.py <commit> [<commit> ...]     e.g. 8587025, or cfabf87..8587025
"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
found = []
for rev in sys.argv[1:]:
    span = rev if '..' in rev else '%s~1..%s' % (rev, rev)
    diff = subprocess.run(['git', '-C', str(ROOT), 'diff', span, '--', 'PROGRESS.md'], capture_output=True, text=True,
                          check=True).stdout
    found += re.findall(r'^\+\| 0x([0-9a-f]+) \|', diff, re.M)
print(','.join(dict.fromkeys(found)))
