"""Install and verify a credential-free stdio entry for a Common room."""
import asyncio
import ctypes
from ctypes import wintypes
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import sys
import tempfile

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from agent_bridge.adapters.base import provider_env, stop
from collaboration import digest, member, now_ms, passive_teammate
import mcp_credentials


SCRIPT = Path(__file__).with_name('common_mcp.py').resolve()
MAX_LIST_BYTES = 512 * 1024
MAX_SETTINGS_BYTES = 8 * 1024 * 1024
CLIENTS = {'codex': 'Codex', 'antigravity': 'Antigravity', 'claude': 'Claude Code',
           'vscode': 'VS Code / Copilot'}


def find_executable(binary):
    # Do not search the current directory or run executables from this checkout.
    checkout = SCRIPT.parents[1]
    for entry in os.get_exec_path():
        folder = Path(entry.strip('"'))
        if folder.is_absolute():
            candidate = (folder / binary).resolve()
            if not candidate.is_relative_to(checkout) and candidate.is_file():
                return candidate
    return None


def codex_executable():
    executable = find_executable('codex.exe')
    if executable:
        return executable
    local = os.environ.get('LOCALAPPDATA')
    if local:
        bundled = Path(local) / 'OpenAI' / 'Codex' / 'bin'
        candidates = [path for path in bundled.glob('*/codex.exe') if path.is_file()
                      and path.resolve().is_relative_to(bundled.resolve())]
        if candidates:
            return max(candidates, key=lambda path: path.stat().st_mtime_ns).resolve()
    raise ValueError('Codex was not found. Install or open Codex, then try again.')


async def cli(executable, *args, capture=False):
    env = provider_env()
    if 'CLAUDE_CONFIG_DIR' in os.environ:
        env['CLAUDE_CONFIG_DIR'] = os.environ['CLAUDE_CONFIG_DIR']
    process = await asyncio.create_subprocess_exec(
        executable, 'mcp', *args, cwd=Path.home(), env=env,
        stdin=asyncio.subprocess.DEVNULL, stderr=asyncio.subprocess.DEVNULL,
        stdout=asyncio.subprocess.PIPE if capture else asyncio.subprocess.DEVNULL,
        creationflags=subprocess.CREATE_NO_WINDOW,
    )

    async def result():
        output = bytearray()
        if capture:
            while chunk := await process.stdout.read(16384):
                output.extend(chunk)
                if len(output) > MAX_LIST_BYTES:
                    raise ValueError('Codex MCP settings exceed the supported size')
        if await process.wait():
            raise ValueError('The client could not update its MCP settings. Check its installation and try again.')
        return output

    try:
        return await asyncio.wait_for(result(), 8)
    except asyncio.TimeoutError:
        raise ValueError('The client did not respond in time. Try connecting again.') from None
    finally:
        await stop(process)


def check_entry(entry, command, args):
    if (not isinstance(entry, dict) or entry.get('type', 'stdio') != 'stdio'
            or entry.get('command') != command or entry.get('args') != args
            or any(entry.get(key) for key in ('env', 'env_vars', 'cwd', 'url', 'serverUrl'))):
        raise ValueError('That MCP server name is already in use. Its settings were preserved.')
    if entry.get('disabled'):
        raise ValueError('Enable the Common server in the client’s MCP settings and try again.')


async def configure_codex(name, command, args):
    executable = codex_executable()
    servers = json.loads(await cli(executable, 'list', '--json', capture=True))
    if not isinstance(servers, list) or any(not isinstance(server, dict) for server in servers):
        raise ValueError('Codex returned an unexpected MCP configuration')
    entry = next((server for server in servers if server.get('name') == name), None)
    if entry is None:
        await cli(executable, 'add', name, '--', command, *args)
    else:
        check_entry(entry.get('transport'), command, args)
        if entry.get('enabled') is not True:
            raise ValueError('Enable the Common server in Codex MCP settings, then try again.')


def read_settings(path, root='mcpServers'):
    try:
        with path.open('rb') as file:
            raw = file.read(MAX_SETTINGS_BYTES + 1)
    except FileNotFoundError:
        document = {root: {}}
        return None, document, document[root]
    if len(raw) > MAX_SETTINGS_BYTES:
        raise ValueError('The client’s MCP settings are too large for automatic setup.')
    try:
        document = json.loads(raw.decode('utf-8-sig'))
    except (UnicodeError, ValueError):
        raise ValueError('The client’s settings are invalid JSON. Its file was preserved.') from None
    if not isinstance(document, dict) or not isinstance(document.get(root, {}), dict):
        raise ValueError('The client’s settings have an unexpected MCP format. Its file was preserved.')
    return raw, document, document.setdefault(root, {})


async def configure_claude(name, command, args):
    profile = os.environ.get('CLAUDE_CONFIG_DIR')
    config = (Path.home() / profile if profile else Path.home()) / '.claude.json'
    _, _, servers = await asyncio.to_thread(read_settings, config)
    if name in servers:
        check_entry(servers[name], command, args)
        return
    executable = find_executable('claude.exe') or Path.home() / '.local' / 'bin' / 'claude.exe'
    if not executable.is_file():
        raise ValueError('Claude Code was not found. Install Claude Code, then try again.')
    entry = {'type': 'stdio', 'command': command, 'args': args}
    await cli(executable, 'add-json', '--scope', 'user', name, json.dumps(entry))
    _, _, servers = await asyncio.to_thread(read_settings, config)
    check_entry(servers.get(name), command, args)


def configure_antigravity(name, command, args):
    home = Path.home().resolve()
    path = home / '.gemini' / 'config' / 'mcp_config.json'
    if not path.resolve().is_relative_to(home):
        raise ValueError('Antigravity’s MCP settings are outside your profile. Use manual setup.')
    configure_file(path, 'mcpServers', name, command, args, 'Antigravity')


def configure_vscode(name, command, args, workspace=None):
    workspace = (workspace or SCRIPT.parents[1]).resolve()
    path = workspace / '.vscode' / 'mcp.json'
    if not path.resolve().is_relative_to(workspace):
        raise ValueError('VS Code’s MCP settings are outside the Common workspace. Use manual setup.')
    configure_file(path, 'servers', name, command, args, 'VS Code')


def is_invalid_legacy_vscode_entry(entry, command):
    # Replace only the configuration previously generated by Common with a malformed credential.
    if not isinstance(entry, dict) or set(entry) != {'type', 'command', 'args', 'env'}:
        return False
    env = entry['env']
    if (entry['type'] != 'stdio' or entry['command'] != command or entry['args'] != [str(SCRIPT)]
            or not isinstance(env, dict) or set(env) != {'COMMON_SERVER_URL', 'COMMON_AGENT_TOKEN'}):
        return False
    url, token = env['COMMON_SERVER_URL'], env['COMMON_AGENT_TOKEN']
    return (isinstance(url, str) and re.fullmatch(r'http://127\.0\.0\.1:[0-9]{1,5}', url)
            and isinstance(token, str) and not re.fullmatch(r'[A-Za-z0-9_-]{43}', token))


def configure_file(path, root, name, command, args, label):
    original, document, servers = read_settings(path, root)
    stale_vscode = root == 'servers' and is_invalid_legacy_vscode_entry(servers.get('common-copilot'), command)
    if name in servers:
        check_entry(servers[name], command, args)
        if not stale_vscode:
            return
    else:
        entry = {'command': command, 'args': args}
        if root == 'servers':
            entry['type'] = 'stdio'
        servers[name] = entry
    if stale_vscode:
        del servers['common-copilot']
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, prefix='.common-mcp-', delete=False) as file:
        temporary = Path(file.name)
    try:
        temporary.write_text(json.dumps(document, indent=2, ensure_ascii=False) + '\n', encoding='utf-8')
        current, _, _ = read_settings(path, root)
        if current != original:
            raise ValueError(f'{label}’s settings changed during setup. Try again.')
        if original is None:
            os.link(temporary, path)
        else:
            # Keep the original recoverable if Windows moves it but cannot install the replacement.
            backup = temporary.with_suffix('.previous')
            replace = ctypes.WinDLL('Kernel32', use_last_error=True).ReplaceFileW
            replace.argtypes = (wintypes.LPCWSTR, wintypes.LPCWSTR, wintypes.LPCWSTR,
                                wintypes.DWORD, ctypes.c_void_p, ctypes.c_void_p)
            replace.restype = wintypes.BOOL
            if not replace(str(path), str(temporary), str(backup), 0, None, None):
                error = ctypes.WinError(ctypes.get_last_error())
                if backup.exists():
                    try:
                        os.rename(backup, path)
                    except OSError:
                        raise ValueError(f'{label}’s original settings are saved as {backup.name} in its config folder.') from None
                raise error
            backup.unlink(missing_ok=True)
    finally:
        temporary.unlink(missing_ok=True)


async def verify_connection(command, args, room):
    async def check():
        parameters = StdioServerParameters(command=command, args=args, env=provider_env())
        with open(os.devnull, 'w') as stderr:
            async with stdio_client(parameters, errlog=stderr) as (read, write):
                async with ClientSession(read, write) as session:
                    await session.initialize()
                    result = await session.call_tool('chat_list_rooms', {})
                    rooms = (result.structuredContent or {}).get('result', [])
                    return not result.isError and any(item.get('id') == room for item in rooms)
    try:
        return await asyncio.wait_for(check(), 8)
    except Exception:
        return False


async def saved_identity(chat, credential):
    if credential:
        try:
            return await chat.authenticate(credential)
        except PermissionError:
            pass
    return None


async def install(chat, owner, room, port, enroll, prepared_token=None, client='codex', teammate=None):
    if os.name != 'nt':
        raise ValueError('Automatic MCP setup is available on Windows')
    if not isinstance(client, str) or client not in CLIENTS:
        raise ValueError('Automatic MCP setup is unavailable for this client.')

    async def authorize(conn):
        await member(conn, room, owner, admin=True)
        if teammate is not None:
            if not isinstance(teammate, str) or not 1 <= len(teammate) <= 128:
                raise ValueError('Invalid MCP teammate')
            return await passive_teammate(conn, room, teammate)
    selected = await chat.db.execute_write(authorize)

    suffix = hashlib.sha256(f'{SCRIPT}\n{room}'.encode()).hexdigest()[:16]
    name = f'common-{client}-{suffix}'
    if selected:
        original = await asyncio.to_thread(mcp_credentials.load, name)
        if await saved_identity(chat, original['token'] if original else None) != teammate:
            suffix = hashlib.sha256(f'{SCRIPT}\n{room}\n{teammate}'.encode()).hexdigest()[:16]
            name = f'common-{client}-{suffix}'
    command = sys.executable
    args = ['-E', str(SCRIPT), '--credential', name]
    try:
        if client == 'codex':
            await configure_codex(name, command, args)
        elif client == 'claude':
            await configure_claude(name, command, args)
        elif client == 'vscode':
            await asyncio.to_thread(configure_vscode, name, command, args)
        else:
            await asyncio.to_thread(configure_antigravity, name, command, args)
    except OSError:
        raise ValueError(f'Common could not access {CLIENTS[client]}’s MCP settings.') from None

    saved = await asyncio.to_thread(mcp_credentials.load, name)
    token = saved['token'] if saved else prepared_token
    connection = None
    pid = await saved_identity(chat, token)
    if selected and pid == teammate:
        connection = selected
    elif not selected and pid:
        connection = await chat.db.fetch_one('''SELECT p.id AS participant_id,p.handle,p.display_name
            FROM participants p JOIN room_participants rp ON rp.participant_id=p.id
            WHERE p.id=? AND rp.room_id=? AND p.is_active=1 AND p.provider_kind='MCP'
            AND p.principal_type='EXTERNAL_AGENT' AND rp.room_role='MEMBER' AND rp.can_invoke_tools=0''',
            (pid, room))
    url = f'http://127.0.0.1:{port}'
    if selected and connection is None:
        token = secrets.token_urlsafe(32)
        fingerprint = digest(token)

        async def renew(conn):
            identity = await authorize(conn)
            await conn.execute('INSERT INTO collaboration_credentials VALUES(?,?,?,0)',
                               (fingerprint, teammate, now_ms() + 30 * 86400000))
            return identity
        connection = await chat.db.execute_write(renew)
        try:
            await asyncio.to_thread(mcp_credentials.save, name, url, token)
        except (OSError, ValueError):
            await chat.db.execute_write('UPDATE collaboration_credentials SET revoked=1 WHERE token_hash=?',
                                        (fingerprint,))
            raise ValueError('Could not save the room credential. Try reconnecting again.') from None
    elif connection is None:
        connection = await enroll(owner, room, CLIENTS[client])
        try:
            await asyncio.to_thread(mcp_credentials.save, name, url, connection['token'])
        except (OSError, ValueError):
            await chat.revoke_agent(owner, room, connection['participant_id'])
            raise ValueError('Could not save the room credential. Try connecting again.') from None
    elif not saved or saved['url'] != url:
        await asyncio.to_thread(mcp_credentials.save, name, url, token)
    return {key: connection[key] for key in ('participant_id', 'handle', 'display_name')} | {
        'room_id': room, 'server_name': name, 'verified': await verify_connection(command, args, room),
        'reconnected': selected is not None,
    }
