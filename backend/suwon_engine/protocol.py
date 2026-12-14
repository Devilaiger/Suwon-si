"""Client for the built-in engine's SDK JSON-RPC wire.

The engine speaks JSON-RPC 2.0, one message per newline-terminated line, over
the byte streams the supervisor owns. This module is the client half of that
wire: it issues requests, answers the server's requests (tool approvals, user
questions) and dispatches notifications.

Wire rules taken from the engine's own protocol definition:

* A frame with both ``id`` and ``method`` is a request; ``id`` alone is a
  response; ``method`` alone is a notification.
* Malformed lines are ignored rather than fatal.
* A request with no registered handler answers ``-32601``; a handler failure
  answers ``-32603``.
* The server may send requests while the client waits for a response, so the
  read loop never blocks on a request.
"""

from __future__ import annotations

import asyncio
import itertools
import json
from typing import Any, Awaitable, Callable, Dict, Optional

#: JSON-RPC error code for an unknown method.
METHOD_NOT_FOUND = -32601
#: JSON-RPC error code for a handler that failed.
INTERNAL_ERROR = -32603


class SdkError(RuntimeError):
    """A JSON-RPC error response from the engine."""

    def __init__(self, code: int, message: str, data: Any = None):
        super().__init__(f'engine error {code}: {message}')
        self.code = code
        self.message = message
        self.data = data


class SdkConnection:
    """One engine child process connection."""

    def __init__(
        self,
        reader: asyncio.StreamReader,
        writer: asyncio.StreamWriter,
        on_server_request: Optional[Callable[[str, dict], Awaitable[Any]]] = None,
        on_notification: Optional[Callable[[str, dict], None]] = None,
    ):
        self._reader = reader
        self._writer = writer
        self._on_server_request = on_server_request
        self._on_notification = on_notification
        self._pending: Dict[str, asyncio.Future] = {}
        self._ids = itertools.count(1)
        self._reader_task: Optional[asyncio.Task] = None
        self._closed = asyncio.Event()
        self._write_lock = asyncio.Lock()

    async def start(self) -> None:
        """Begin reading frames from the engine."""
        self._reader_task = asyncio.create_task(self._read_loop())

    @property
    def closed(self) -> asyncio.Event:
        """Set when the engine closed the transport."""
        return self._closed

    async def request(self, method: str, params: Optional[dict] = None) -> Any:
        """Send a request and wait for its response."""
        if self._closed.is_set():
            raise SdkError(INTERNAL_ERROR, 'engine transport is closed')
        request_id = str(next(self._ids))
        future: asyncio.Future = asyncio.get_running_loop().create_future()
        self._pending[request_id] = future
        await self._send({'jsonrpc': '2.0', 'id': request_id, 'method': method,
                          'params': params or {}})
        try:
            return await future
        finally:
            self._pending.pop(request_id, None)

    async def notify(self, method: str, params: Optional[dict] = None) -> None:
        """Send a notification."""
        await self._send({'jsonrpc': '2.0', 'method': method, 'params': params or {}})

    async def _send(self, message: dict) -> None:
        payload = json.dumps(message, separators=(',', ':'), ensure_ascii=False)
        async with self._write_lock:
            if self._closed.is_set():
                raise SdkError(INTERNAL_ERROR, 'engine transport is closed')
            self._writer.write(payload.encode('utf-8') + b'\n')
            await self._writer.drain()

    async def _read_loop(self) -> None:
        try:
            while True:
                line = await self._reader.readline()
                if not line:
                    break
                text = line.decode('utf-8', 'replace').strip()
                if not text:
                    continue
                try:
                    message = json.loads(text)
                except json.JSONDecodeError:
                    continue
                if isinstance(message, dict):
                    self._dispatch(message)
        except (asyncio.CancelledError, ConnectionResetError, BrokenPipeError):
            raise
        finally:
            self._closed.set()
            self._fail_pending('engine transport closed')

    def _dispatch(self, message: dict) -> None:
        if 'method' in message and 'id' in message:
            asyncio.create_task(self._serve_request(message))
            return
        if 'method' in message:
            if self._on_notification:
                try:
                    self._on_notification(message['method'], message.get('params') or {})
                except Exception:
                    pass
            return
        if 'id' in message:
            future = self._pending.pop(str(message['id']), None)
            if future is None or future.done():
                return
            error = message.get('error')
            if error:
                future.set_exception(SdkError(
                    int(error.get('code', INTERNAL_ERROR)),
                    str(error.get('message', 'engine error')),
                    error.get('data'),
                ))
            else:
                future.set_result(message.get('result'))

    async def _serve_request(self, message: dict) -> None:
        """Answer one server-to-client request."""
        request_id = message['id']
        method = message['method']
        params = message.get('params') or {}
        if self._on_server_request is None:
            await self._respond_error(request_id, METHOD_NOT_FOUND, f'no handler for {method}')
            return
        try:
            result = await self._on_server_request(method, params)
        except Exception as error:
            await self._respond_error(request_id, INTERNAL_ERROR, str(error))
            return
        await self._send({'jsonrpc': '2.0', 'id': request_id, 'result': result})

    async def _respond_error(self, request_id: Any, code: int, message: str) -> None:
        try:
            await self._send({'jsonrpc': '2.0', 'id': request_id,
                              'error': {'code': code, 'message': message}})
        except Exception:
            pass

    def _fail_pending(self, reason: str) -> None:
        for future in list(self._pending.values()):
            if not future.done():
                future.set_exception(SdkError(INTERNAL_ERROR, reason))
        self._pending.clear()

    async def close(self) -> None:
        """Close the transport and stop reading."""
        self._closed.set()
        if self._reader_task and not self._reader_task.done():
            self._reader_task.cancel()
            try:
                await self._reader_task
            except (asyncio.CancelledError, Exception):
                pass
        try:
            self._writer.close()
        except Exception:
            pass
