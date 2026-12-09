import asyncio
import os
import socket
from pathlib import Path
import uvicorn
import chat_system_pb2 as pb
from collaboration import Collaboration
from collaboration_http import create_app


async def start_collaboration(db, orchestrator, owner, token):
    async def publish(mid):
        row = await db.fetch_one('SELECT * FROM messages WHERE id=?', (mid,))
        if not row:
            return
        role = {'HUMAN': 1, 'PRIMARY_AI': 2, 'EXTERNAL_AGENT': 3, 'SYSTEM': 4}[row['sender_type']]
        status = {'STREAMING': 1, 'COMPLETED': 2, 'INTERRUPTED': 3, 'FAILED': 4}.get(row['status'], 2)
        await orchestrator.broadcast_event(pb.ServerStreamEvent(
            trace_id=row['trace_id'],
            server_timestamp_ms=row['created_at_ms'],
            message_created=pb.MessageRecord(
                id=mid,
                room_id=row['room_id'],
                room_seq=row['room_seq'],
                sender_id=row['sender_id'],
                sender_type=role,
                parent_message_id=row['parent_message_id'] or '',
                message_kind=1,
                status=status,
                content_text=row['content_text'],
                metadata_json=row['metadata_json'],
                trace_id=row['trace_id'],
                created_at_ms=row['created_at_ms'],
                updated_at_ms=row['updated_at_ms'],
            ),
        ))

    chat = Collaboration(db, publish)
    await chat.start()
    sock = socket.socket()
    try:
        sock.bind(('127.0.0.1', int(os.environ.get('COMMON_HTTP_PORT', '8765'))))
        sock.listen(128)
    except BaseException:
        sock.close()
        raise
    port = sock.getsockname()[1]
    app = create_app(chat, owner, token, bound_port=port)
    server = uvicorn.Server(uvicorn.Config(app, log_level='warning', access_log=False, proxy_headers=False, limit_concurrency=64))
    task = asyncio.create_task(server.serve(sockets=[sock]))
    for _ in range(100):
        if task.done():
            await task
        if server.started:
            break
        await asyncio.sleep(.05)
    if not server.started:
        server.should_exit = True
        await task
        raise RuntimeError('Collaboration HTTP server did not start')
    ready = os.environ.get('GLOBAL_CHAT_READY_FILE')
    if ready:
        path = Path(ready + '.http')
        temporary = Path(str(path) + '.tmp')
        await asyncio.to_thread(temporary.write_text, str(port), encoding='ascii')
        await asyncio.to_thread(os.replace, temporary, path)
    print(f'[+] Collaboration HTTP/MCP ready on 127.0.0.1:{port}')
    return chat, server, task
