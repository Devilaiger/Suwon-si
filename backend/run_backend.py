"""
Global Chat & Tool-Call System — Backend Server Entrypoint
Usage: py -3.10 run_backend.py [--port 50051]
"""

import os
import sys
import asyncio
import signal
import grpc
from pathlib import Path

from db import DatabaseManager
from storage import BlobStoreManager
from orchestrator import MultiAgentOrchestrator
from server import ChatOrchestratorService
import chat_system_pb2_grpc as pb2_grpc

DEFAULT_HOST = "127.0.0.1"
DEFAULT_PORT = 50051

async def serve(host: str = DEFAULT_HOST, port: int = DEFAULT_PORT):
    if host != "127.0.0.1":
        raise ValueError("Only loopback binding is supported")
    from security import AuthInterceptor
    auth = AuthInterceptor(os.environ.get("GLOBAL_CHAT_SESSION_TOKEN", ""))
    db = DatabaseManager()
    await db.start()
    storage = BlobStoreManager()
    orchestrator = MultiAgentOrchestrator(db, storage)

    server = grpc.aio.server(
        interceptors=[auth],
        maximum_concurrent_rpcs=32,
        options=[
            ("grpc.max_receive_message_length", 8 * 1024 * 1024),
            ("grpc.max_send_message_length", 8 * 1024 * 1024),
            ("grpc.keepalive_time_ms", 30000),
            ("grpc.keepalive_timeout_ms", 10000)
        ]
    )

    owner = await db.fetch_one("SELECT id FROM participants WHERE handle='@user' AND principal_type='HUMAN' AND is_active=1")
    if owner is None:
        raise RuntimeError("No verified local operator is configured")
    from collaboration_runtime import start_collaboration
    try:
        collaboration, http_server, http_task = await start_collaboration(db,orchestrator,owner['id'],os.environ['GLOBAL_CHAT_SESSION_TOKEN'])
    except OSError as error:
        await server.stop(grace=0)
        await orchestrator.stop(permanent=True)
        await db.close()
        raise RuntimeError('Common MCP port is unavailable. Stop the existing Common/terminal server, or set COMMON_HTTP_PORT to a free port before launching.') from error
    service = ChatOrchestratorService(db, storage, orchestrator, owner["id"])
    service.collaboration = collaboration
    from suwon_engine.engine import EngineSupervisor
    engine = EngineSupervisor(db)
    await engine.start()
    service.engine = engine
    pb2_grpc.add_ChatOrchestratorServicer_to_server(service, server)

    listen_addr = f"{host}:{port}"
    bound_port = server.add_insecure_port(listen_addr)
    listen_addr = f"{host}:{bound_port}"
    print(f"[+] Global Chat & Tool-Call gRPC Backend starting on {listen_addr}...")
    await server.start()
    ready_file = os.environ.get("GLOBAL_CHAT_READY_FILE")
    if ready_file:
        # Publish the actual OS-assigned port only after gRPC is listening.
        path = Path(ready_file)
        temporary = path.with_suffix(".tmp")
        await asyncio.to_thread(temporary.write_text, str(bound_port), encoding="ascii")
        await asyncio.to_thread(os.replace, temporary, path)
    print(f"[SUCCESS] Backend online. Ready for GPUI frontend connection on {listen_addr}.")

    stop_event = asyncio.Event()

    def signal_handler():
        print("\n[!] Shutdown signal received. Initiating graceful shutdown...")
        stop_event.set()

    loop = asyncio.get_running_loop()
    for sig in (signal.SIGINT, signal.SIGTERM):
        try:
            loop.add_signal_handler(sig, signal_handler)
        except NotImplementedError:
            # Windows does not support add_signal_handler for all signals
            pass

    try:
        await stop_event.wait()
    except (asyncio.CancelledError, KeyboardInterrupt):
        pass
    finally:
        http_server.should_exit = True
        await http_task
        print("[+] Stopping gRPC server...")
        await server.stop(grace=3.0)
        # The engine is a child process of this backend. It is reclaimed here.
        await engine.stop_all()
        await orchestrator.stop(permanent=True)
        await db.close()
        print("[+] Backend shutdown complete.")

if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 and sys.argv[1].isdigit() else DEFAULT_PORT
    try:
        asyncio.run(serve(DEFAULT_HOST, port))
    except KeyboardInterrupt:
        pass

