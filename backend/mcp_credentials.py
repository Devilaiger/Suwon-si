"""Room-scoped MCP credentials in Windows Credential Manager."""
import ctypes
from ctypes import wintypes
import json
import re


CRED_TYPE_GENERIC = 1
CRED_PERSIST_LOCAL_MACHINE = 2
ERROR_NOT_FOUND = 1168


class Credential(ctypes.Structure):
    _fields_ = [
        ('flags', wintypes.DWORD), ('type', wintypes.DWORD),
        ('target', wintypes.LPWSTR), ('comment', wintypes.LPWSTR),
        ('last_written', wintypes.FILETIME), ('size', wintypes.DWORD),
        ('blob', ctypes.c_void_p), ('persist', wintypes.DWORD),
        ('attribute_count', wintypes.DWORD), ('attributes', ctypes.c_void_p),
        ('target_alias', wintypes.LPWSTR), ('user', wintypes.LPWSTR),
    ]


def target(name):
    if not re.fullmatch(r'common-(codex|claude|antigravity|vscode)-[0-9a-f]{16}', name):
        raise ValueError('Invalid Common MCP connection name')
    namespace = 'Common/CodexMCP/' if name.startswith('common-codex-') else 'Common/AgentMCP/'
    return namespace + name


def save(name, url, token):
    api = ctypes.WinDLL('Advapi32', use_last_error=True)
    api.CredWriteW.argtypes = (ctypes.POINTER(Credential), wintypes.DWORD)
    api.CredWriteW.restype = wintypes.BOOL
    encoded = json.dumps({'url': url, 'token': token}).encode('utf-8')
    blob = ctypes.create_string_buffer(encoded)
    entry = Credential(type=CRED_TYPE_GENERIC, target=target(name), size=len(encoded),
                       blob=ctypes.addressof(blob), persist=CRED_PERSIST_LOCAL_MACHINE, user='Common')
    try:
        if not api.CredWriteW(ctypes.byref(entry), 0):
            raise OSError('Could not save the Common credential in Windows Credential Manager')
    finally:
        ctypes.memset(blob, 0, len(blob))


def load(name):
    api = ctypes.WinDLL('Advapi32', use_last_error=True)
    pointer = ctypes.POINTER(Credential)
    api.CredReadW.argtypes = (wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, ctypes.POINTER(pointer))
    api.CredReadW.restype = wintypes.BOOL
    api.CredFree.argtypes = (ctypes.c_void_p,)
    api.CredFree.restype = None
    entry = pointer()
    if not api.CredReadW(target(name), CRED_TYPE_GENERIC, 0, ctypes.byref(entry)):
        if ctypes.get_last_error() == ERROR_NOT_FOUND:
            return None
        raise OSError('Could not read the Common credential in Windows Credential Manager')
    try:
        if not 0 < entry.contents.size <= 1024:
            raise ValueError('Invalid saved Common MCP credential')
        value = json.loads(ctypes.string_at(entry.contents.blob, entry.contents.size))
        if (not isinstance(value, dict) or not isinstance(value.get('url'), str) or not isinstance(value.get('token'), str)
                or not re.fullmatch(r'http://127\.0\.0\.1:[0-9]{1,5}', value['url'])
                or not re.fullmatch(r'[A-Za-z0-9_-]{43}', value['token'])):
            raise ValueError('Invalid saved Common MCP credential')
        return value
    finally:
        api.CredFree(entry)


# ── Engine model credentials ────────────────────────────────────────────────
#
# The engine's model secrets live in their own credential namespace. They are
# never MCP connection tokens and never share their storage with them.


def llm_target(name):
    if not re.fullmatch(r'common-llm-[a-z0-9]{1,32}', name):
        raise ValueError('Invalid Common engine credential name')
    return 'Common/EngineLLM/' + name


def save_llm(name, secret):
    """Store one engine model secret in Windows Credential Manager."""
    if not isinstance(secret, str) or not 1 <= len(secret) <= 1024:
        raise ValueError('Invalid engine model credential')
    api = ctypes.WinDLL('Advapi32', use_last_error=True)
    api.CredWriteW.argtypes = (ctypes.POINTER(Credential), wintypes.DWORD)
    api.CredWriteW.restype = wintypes.BOOL
    encoded = secret.encode('utf-8')
    blob = ctypes.create_string_buffer(encoded)
    entry = Credential(type=CRED_TYPE_GENERIC, target=llm_target(name), size=len(encoded),
                       blob=ctypes.addressof(blob), persist=CRED_PERSIST_LOCAL_MACHINE, user='Common')
    try:
        if not api.CredWriteW(ctypes.byref(entry), 0):
            raise OSError('Could not save the engine credential in Windows Credential Manager')
    finally:
        ctypes.memset(blob, 0, len(encoded))


def load_llm(name):
    """Read one engine model secret. Returns None when it is not stored."""
    api = ctypes.WinDLL('Advapi32', use_last_error=True)
    pointer = ctypes.POINTER(Credential)
    api.CredReadW.argtypes = (wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, ctypes.POINTER(pointer))
    api.CredReadW.restype = wintypes.BOOL
    api.CredFree.argtypes = (ctypes.c_void_p,)
    api.CredFree.restype = None
    entry = pointer()
    if not api.CredReadW(llm_target(name), CRED_TYPE_GENERIC, 0, ctypes.byref(entry)):
        if ctypes.get_last_error() == ERROR_NOT_FOUND:
            return None
        raise OSError('Could not read the engine credential in Windows Credential Manager')
    try:
        if not 0 < entry.contents.size <= 1024:
            raise ValueError('Invalid saved engine credential')
        return ctypes.string_at(entry.contents.blob, entry.contents.size).decode('utf-8')
    finally:
        api.CredFree(entry)


def delete_llm(name):
    """Remove one engine model secret."""
    api = ctypes.WinDLL('Advapi32', use_last_error=True)
    api.CredDeleteW.argtypes = (wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD)
    api.CredDeleteW.restype = wintypes.BOOL
    if not api.CredDeleteW(llm_target(name), CRED_TYPE_GENERIC, 0):
        if ctypes.get_last_error() == ERROR_NOT_FOUND:
            return
        raise OSError('Could not delete the engine credential in Windows Credential Manager')
