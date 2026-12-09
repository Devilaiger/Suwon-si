"""Run Common's authenticated room/MCP server without the desktop or a browser.

Usage: py -3.10 backend/run_mcp_server.py [--port 8765]
Stop with Ctrl+C. Existing invited-agent credentials remain valid in the same DB.
"""
import argparse
import asyncio
import os
import secrets
from db import DatabaseManager
from collaboration_runtime import start_collaboration

class HeadlessEvents:
    async def broadcast_event(self, event):
        # Remote HTTP/MCP clients consume durable room history directly.
        pass

async def run(port):
    os.environ['COMMON_HTTP_PORT'] = str(port)
    db = DatabaseManager()
    await db.start()
    server = task = None
    try:
        owner = await db.fetch_one("SELECT id FROM participants WHERE handle='@user' AND principal_type='HUMAN' AND is_active=1")
        if not owner: raise RuntimeError('No local room owner is configured')
        _, server, task = await start_collaboration(db, HeadlessEvents(), owner['id'], secrets.token_urlsafe(32))
        print('Common MCP server is running without desktop/browser windows. Ctrl+C stops it.')
        print('Existing agent credentials work. Create new connections through the desktop setup screen.')
        await task
    finally:
        if server: server.should_exit = True
        if task and not task.done():
            try: await task
            except asyncio.CancelledError: pass
        await db.close()

if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--port',type=int,default=8765)
    args = parser.parse_args()
    if not 1 <= args.port <= 65535: parser.error('port must be between 1 and 65535')
    try: asyncio.run(run(args.port))
    except KeyboardInterrupt: pass
    except OSError:
        parser.exit(1,'Cannot bind the MCP port. Stop the existing Common server or choose --port with a free port.\n')
