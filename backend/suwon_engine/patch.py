"""Rendering of the engine's composition overlay.

The engine reads its composition as a patch document: a list of row
operations applied over the profile's own rows. Suwon-si uses this to add its
provider routes and its policy hook without editing the bundled engine source.

Only the shapes this overlay needs are supported: a list of rows, each either
an insert (``{'insert': [row, ...]}``) or an update of one named row
(``{'id': ..., 'config': {...}}``). Values are strings, integers, booleans,
``None``, lists and mappings.
"""

from __future__ import annotations

import json
import re
from typing import Any, Dict, Iterable, List

#: A plain (unquoted) YAML scalar must not start with an indicator character
#: and must not contain a colon-space. This allowlist is deliberately narrow:
#: quoting a string is always valid, so an unquoted string has to earn it.
_PLAIN_SAFE = re.compile(r'^[A-Za-z0-9_][A-Za-z0-9_.-]*$')


def _scalar(value: Any) -> str:
    """Render one scalar in the overlay's YAML subset."""
    if value is None:
        return 'null'
    if value is True:
        return 'true'
    if value is False:
        return 'false'
    if isinstance(value, int):
        return str(value)
    if isinstance(value, float):
        return repr(value)
    text = str(value)
    if _PLAIN_SAFE.match(text):
        return text
    # JSON string syntax is valid YAML double-quoted syntax.
    return json.dumps(text, ensure_ascii=False)


def _render(value: Any, indent: int) -> List[str]:
    """Render a nested value as YAML lines."""
    pad = ' ' * indent
    if isinstance(value, dict):
        lines: List[str] = []
        for key, item in value.items():
            if isinstance(item, (dict, list)) and item:
                lines.append(f'{pad}{_scalar(key)}:')
                lines.extend(_render(item, indent + 2))
            elif isinstance(item, (dict, list)):
                lines.append(f'{pad}{_scalar(key)}: {"{}" if isinstance(item, dict) else "[]"}')
            else:
                lines.append(f'{pad}{_scalar(key)}: {_scalar(item)}')
        return lines
    if isinstance(value, list):
        lines = []
        for item in value:
            if isinstance(item, (dict, list)) and item:
                rendered = _render(item, indent + 2)
                first = rendered[0].lstrip()
                lines.append(f'{pad}- {first}')
                lines.extend(rendered[1:])
            else:
                lines.append(f'{pad}- {_scalar(item)}')
        return lines
    return [f'{pad}{_scalar(value)}']


def render_patch(rows: Iterable[Dict[str, Any]]) -> str:
    """Render patch rows as the engine's patch document."""
    document: List[Any] = list(rows)
    lines = _render(document, 0)
    return '\n'.join(lines) + '\n'
