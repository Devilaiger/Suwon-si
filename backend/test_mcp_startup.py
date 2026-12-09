import asyncio
import socket
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import httpx
from db import DatabaseManager
from collaboration_runtime import start_collaboration
import run_mcp_server


class StartupTests(unittest.IsolatedAsyncioTestCase):
    async def test_headless_serves_then_closes_database(self):
        with tempfile.TemporaryDirectory() as temporary:
            db = DatabaseManager(str(Path(temporary) / 'chat.db'))
            async def start(db, events, owner, token):
                chat, server, task = await start_collaboration(db, events, owner, token)
                async with httpx.AsyncClient() as client:
                    response = await client.post(f'http://127.0.0.1:{server.servers[0].sockets[0].getsockname()[1]}/api/list_rooms',
                        headers={'Authorization':'Bearer '+token}, json={})
                    self.assertEqual(response.status_code,200)
                server.should_exit = True
                return chat, server, task
            with patch.object(run_mcp_server,'DatabaseManager',return_value=db), patch.object(run_mcp_server,'start_collaboration',side_effect=start), patch.dict('os.environ',{},clear=False):
                await asyncio.wait_for(run_mcp_server.run(0),10)

    async def test_occupied_port_fails_without_starting_second_server(self):
        with tempfile.TemporaryDirectory() as temporary, socket.socket() as listener:
            listener.bind(('127.0.0.1',0)); listener.listen(1)
            db = DatabaseManager(str(Path(temporary) / 'chat.db'))
            with patch.object(run_mcp_server,'DatabaseManager',return_value=db), patch.dict('os.environ',{},clear=False):
                with self.assertRaises(OSError):
                    await run_mcp_server.run(listener.getsockname()[1])

if __name__ == '__main__': unittest.main()
