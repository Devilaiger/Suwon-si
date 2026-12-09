"""Verify the launcher owns a compatible, authenticated backend, not just an open port."""
import asyncio
import os
import sys

import grpc
import chat_system_pb2 as pb
import chat_system_pb2_grpc as rpc


async def check_ready(target="127.0.0.1:50051", token=None):
    token = token if token is not None else os.environ.get("GLOBAL_CHAT_SESSION_TOKEN", "")
    if not token:
        return 1
    async with grpc.aio.insecure_channel(target) as channel:
        try:
            reply = await rpc.ChatOrchestratorStub(channel).Handshake(
                pb.HandshakeRequest(client_protocol_version=1),
                metadata=[("authorization", "Bearer " + token)],
                timeout=20, wait_for_ready=True,
            )
            return 0 if reply.server_protocol_version == 1 else 1
        except grpc.aio.AioRpcError as error:
            print("Backend readiness failed: " + error.code().name, file=sys.stderr)
            return 1


if __name__ == "__main__":
    port = int(os.environ.get("GLOBAL_CHAT_PORT", "50051"))
    if not 1 <= port <= 65535:
        sys.exit("Invalid local backend port")
    sys.exit(asyncio.run(check_ready(f"127.0.0.1:{port}")))
