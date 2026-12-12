"""Authenticated HTTP and MCP adapters for the existing collaboration service."""
import asyncio
import hmac
import json
import os
import time
from contextlib import asynccontextmanager
from pathlib import Path
from typing import Annotated, Literal
from urllib.parse import urlsplit

from fastapi import FastAPI, Request
from fastapi.responses import FileResponse, JSONResponse
from mcp.server.fastmcp import Context, FastMCP
from mcp.server.transport_security import TransportSecuritySettings
from pydantic import BaseModel, Field

from invitation_email import gmail_settings, send_invitation, validate_email


class RoomSummary(BaseModel):
    id: str
    title: str
    room_kind: str = 'MULTI_AGENT'
    room_role: str = 'MEMBER'
    max_consecutive_agent_hops: int = Field(ge=1, le=100)


class MemberSummary(BaseModel):
    id: str
    display_name: str
    handle: str
    principal_type: Literal['HUMAN', 'PRIMARY_AI', 'EXTERNAL_AGENT', 'SYSTEM']
    provider_kind: str
    model_identifier: str = ''
    room_role: Literal['OWNER', 'MODERATOR', 'MEMBER', 'OBSERVER']
    description: str = ''
    presence: Literal['active_waiter', 'recently_seen', 'not_observed'] = 'not_observed'
    last_seen_at_ms: int | None = None


class ChatMessageItem(BaseModel):
    id: str
    room_id: str
    room_seq: int = Field(ge=1)
    sender_id: str
    sender_type: Literal['HUMAN', 'PRIMARY_AI', 'EXTERNAL_AGENT', 'SYSTEM']
    display_name: str
    handle: str = ''
    parent_message_id: str | None = None
    status: str = 'COMPLETED'
    content_text: str
    handoff_depth: int = Field(default=0, ge=0)
    recipient_ids: list[str] = Field(default_factory=list)
    created_at_ms: int


class ContextRoomInfo(BaseModel):
    id: str
    title: str
    max_consecutive_agent_hops: int


class RoomContextOutput(BaseModel):
    room: ContextRoomInfo
    members: list[MemberSummary]
    triggering_message: ChatMessageItem | None = None
    parent_chain: list[ChatMessageItem] = Field(default_factory=list)
    messages: list[ChatMessageItem]
    history_is_bounded: bool = True
    history_is_truncated: bool = False
    total_messages: int = Field(ge=0)
    earliest_room_seq: int | None = None
    latest_room_seq: int | None = None


class SendMessageOutput(BaseModel):
    message_id: str
    room_seq: int = Field(ge=0)
    handoff_depth: int = Field(default=0, ge=0)
    recipient_ids: list[str] = Field(default_factory=list)
    duplicate: bool = False


class InboxDeliveryItem(BaseModel):
    message_id: str
    state: Literal['pending', 'claimed']
    room_id: str
    room_title: str = ''
    room_seq: int = Field(ge=1)
    sender_id: str
    sender_type: str = 'HUMAN'
    sender_display_name: str = ''
    parent_message_id: str | None = None
    content_text: str
    created_at_ms: int
    handoff_depth: int = Field(default=0, ge=0)
    max_consecutive_agent_hops: int = Field(default=8, ge=1)


class ClaimDeliveryOutput(BaseModel):
    message_id: str
    lease: str
    lease_seconds: int = Field(ge=1)


class RenewDeliveryOutput(BaseModel):
    lease_seconds: int = Field(ge=1)


class CompleteDeliveryOutput(BaseModel):
    completed: bool


def create_app(chat, owner_id, owner_token, bound_port=None):
    public = os.environ.get('COMMON_PUBLIC_URL', '').rstrip('/')
    hosts = ['localhost', '127.0.0.1', '[::1]', 'localhost:*', '127.0.0.1:*', '[::1]:*']
    if public:
        split_pub = urlsplit(public)
        if split_pub.netloc:
            hosts.append(split_pub.netloc)
        if split_pub.hostname and split_pub.hostname not in hosts:
            hosts.append(split_pub.hostname)
    mcp = FastMCP(
        'Common Chat',
        stateless_http=True,
        json_response=True,
        streamable_http_path='/',
        transport_security=TransportSecuritySettings(
            allowed_hosts=hosts,
            allowed_origins=['http://localhost:*', 'http://127.0.0.1:*'] + ([public] if public else []),
        ),
    )

    async def principal_with_token(request):
        header = request.headers.get('authorization', '')
        if not header.startswith('Bearer '):
            raise PermissionError('Authentication required')
        token = header[7:]
        if owner_token and hmac.compare_digest(token.encode('utf-8'), owner_token.encode('utf-8')):
            if not request.client or request.client.host not in ('127.0.0.1', '::1', 'testclient'):
                raise PermissionError('Local operator connection required')
            return owner_id, None
        return await chat.authenticate(token), token

    async def principal(request):
        pid, _ = await principal_with_token(request)
        return pid

    mcp_setup_lock = asyncio.Lock()
    local_agents = None
    if bound_port and owner_token and os.name == 'nt':
        from local_agent_launch import LocalAgentLaunch
        local_agents = LocalAgentLaunch(chat, bound_port)
        chat.on_direct_message = local_agents.on_direct_message

    async def enroll_mcp_agent(pid, room, name):
        import secrets
        invitation = await chat.invite(pid, room, 'MEMBER', 'EXTERNAL_AGENT')
        return await chat.redeem(invitation['invite_token'], name + ' ' + secrets.token_hex(3))

    async def call(pid, operation, data, raw_token=None):
        room = data.get('room_id', '')
        if operation == 'sign_in_copilot':
            if pid != owner_id or raw_token is not None:
                raise PermissionError('Local operator required')
            if local_agents is None:
                raise ValueError('Local Copilot CLI sign-in is unavailable.')
            try:
                return await local_agents.sign_in_copilot()
            except OSError:
                raise ValueError('Common could not open Copilot CLI sign-in.') from None
        if operation == 'launch_local_agent':
            if pid != owner_id or raw_token is not None:
                raise PermissionError('Local operator required')
            if local_agents is None:
                raise ValueError('Local automatic execution is unavailable.')
            try:
                return await local_agents.enable(pid, room, data.get('provider'), enroll_mcp_agent,
                                                 data.get('participant_id'), data.get('include_pending', False))
            except PermissionError:
                raise
            except OSError:
                raise ValueError('Common could not prepare the local automatic agent.') from None
        if operation in ('connect_codex_mcp', 'connect_local_mcp'):
            if pid != owner_id or raw_token is not None or not bound_port:
                raise PermissionError('Local operator required')
            from local_mcp_setup import install
            client = 'codex' if operation == 'connect_codex_mcp' else data.get('client')
            async with mcp_setup_lock:
                try:
                    return await install(chat, pid, room, bound_port, enroll_mcp_agent,
                                         data.get('agent_token'), client, data.get('participant_id'))
                except PermissionError:
                    raise
                except OSError:
                    raise ValueError('Common could not access the client’s settings or Windows Credential Manager.') from None
        if operation == 'create_agent_connection':
            if pid != owner_id or not bound_port: raise PermissionError('Local operator required')
            import sys
            name = data.get('client', 'Coding agent')
            if not isinstance(name,str) or not 1 <= len(name) <= 60: raise ValueError('Invalid client name')
            connection = await enroll_mcp_agent(pid, room, name)
            connection.update(server_url=f'http://127.0.0.1:{bound_port}',
                python=sys.executable, script=str(Path(__file__).with_name('common_mcp.py')))
            return connection
        if operation == 'publish_local_reply':
            if pid != owner_id:
                raise PermissionError('Local operator required')
            return await chat.route_local_reply(pid, data['message_id'], data.get('lease'))
        if operation == 'bridge_diagnostics':
            if pid != owner_id or raw_token is not None:
                raise PermissionError('Local operator required')
            from collaboration_desktop import external_delivery_diagnostics
            return await external_delivery_diagnostics(chat, pid, room)
        if operation == 'create_bridge_connection':
            if pid != owner_id or raw_token is not None or not bound_port:
                raise PermissionError('Local operator required')
            import sys
            result = await chat.gateway.enroll(pid, room, data['participant_id'], data['provider'],
                                               data['mode'], data['workspace'], data.get('conversation_id'))
            return dict(result, python=sys.executable, backend_dir=str(Path(__file__).resolve().parent),
                        server_url=f'http://127.0.0.1:{bound_port}')
        if operation == 'bridge_status':
            if pid != owner_id or raw_token is not None:
                raise PermissionError('Local operator required')
            return await chat.gateway.status(pid, room)
        if operation == 'cancel_bridge_execution':
            if pid != owner_id or raw_token is not None:
                raise PermissionError('Local operator required')
            return await chat.gateway.cancel(pid, room, data['execution_id'])
        if operation == 'resolve_bridge_execution':
            if pid != owner_id or raw_token is not None:
                raise PermissionError('Local operator required')
            return await chat.gateway.resolve(pid, room, data['execution_id'], data.get('retry', False))
        if operation == 'desktop_poll':
            if pid != owner_id:
                raise PermissionError('Local operator required')
            from collaboration_desktop import poll_desktop
            return await poll_desktop(
                chat,
                pid,
                data.get('supported_ids', []),
                data.get('leases', []),
                include_expired=bool(data.get('protocol') == 2),
            )
        if operation == 'desktop_fail':
            if pid != owner_id:
                raise PermissionError('Local operator required')
            from collaboration import digest, member, one
            async def fail(conn):
                row = await one(conn, 'SELECT room_id FROM messages WHERE id=?', (data['parent_message_id'],))
                if not row:
                    raise ValueError('Unknown delivery')
                await member(conn, row['room_id'], pid, admin=True)
                cur = await conn.execute(
                    "UPDATE collaboration_deliveries SET state='cancelled',lease_token=NULL WHERE message_id=? AND recipient_id=? AND state='claimed' AND lease_token=?",
                    (data['parent_message_id'], data['participant_id'], digest(data['lease'])),
                )
                if cur.rowcount != 1:
                    raise ValueError('Invalid delivery lease')
                return {'cancelled': True}
            return await chat.db.execute_write(fail)
        if operation == 'whoami':
            user = await chat.db.fetch_one(
                'SELECT id,display_name,handle,principal_type,provider_kind,COALESCE(model_identifier,\'\') AS model_identifier FROM participants WHERE id=? AND is_active=1',
                (pid,),
            )
            if not user:
                raise PermissionError('Authentication required')
            user['rooms'] = await chat.rooms(pid)
            return user
        if operation == 'list_rooms':
            return await chat.rooms(pid)
        if operation == 'list_members':
            return await chat.members(pid, room)
        if operation == 'read_messages':
            return await chat.messages(pid, room, data.get('after', 0), data.get('limit', 50), data.get('before'))
        if operation == 'get_context':
            return await chat.context(pid, room, data.get('message_id'))
        if operation == 'send_message':
            return await chat.send(pid, room, data['text'], data.get('recipients', []), data['nonce'], data.get('parent_message_id'))
        if operation == 'get_inbox':
            return await chat.inbox(pid)
        if operation == 'claim_delivery':
            return await chat.claim(pid, data['message_id'])
        if operation == 'renew_delivery':
            return await chat.renew(pid, data['message_id'], data['lease'])
        if operation == 'remove_member':
            return await chat.remove_member(pid, room, data['participant_id'], revoke_credentials=bool(data.get('revoke_credentials', False)))
        if operation == 'revoke_member':
            return await chat.revoke_agent(pid, room, data['participant_id'])
        if operation == 'complete_delivery':
            return await chat.complete(pid, data['message_id'], data['lease'], data['response_id'])
        if operation == 'wait_for_events':
            timeout = data.get('timeout_seconds', 20)
            after = data.get('after', 0)
            if type(timeout) is not int or not 0 <= timeout <= 25:
                raise ValueError('Invalid timeout')
            if type(after) is not int or after < 0:
                raise ValueError('Invalid cursor')
            deadline = time.monotonic() + timeout
            chat.observe(pid, waiter_delta=1)
            try:
                while True:
                    # Recheck credential/revocation and room membership on every poll.
                    await chat.verify_active(pid, raw_token)
                    result = await chat.messages(pid, room, after, 100)
                    if result or time.monotonic() >= deadline:
                        return result
                    await asyncio.sleep(.5)
            finally:
                chat.observe(pid, waiter_delta=-1)
        if operation in ('create_invite', 'email_invite'):
            base = os.environ.get('COMMON_PUBLIC_URL', '').rstrip('/')
            local_only = False
            if not base:
                if operation == 'email_invite' or not bound_port:
                    raise ValueError('Configure COMMON_PUBLIC_URL before creating shareable invitations')
                base = f'http://127.0.0.1:{bound_port}'
                local_only = True
            else:
                parsed = urlsplit(base)
                if (parsed.scheme != 'https' and not (parsed.scheme == 'http' and parsed.hostname in ('localhost', '127.0.0.1', '::1'))) or parsed.username or parsed.password or parsed.query or parsed.fragment or parsed.path not in ('', '/'):
                    raise ValueError('COMMON_PUBLIC_URL must be an HTTPS origin (HTTP is allowed only on localhost)')
                if parsed.hostname in ('localhost', '127.0.0.1', '::1'):
                    local_only = True
            if operation == 'email_invite':
                validate_email(data.get('email'))
                gmail_settings()
            result = await chat.invite(pid, room, data.get('role', 'MEMBER'), data.get('principal_type', 'HUMAN'))
            token = result.pop('invite_token')
            result['join_url'] = base + '/#invite=' + token
            result['local_only'] = local_only
            if operation == 'email_invite':
                try:
                    return await asyncio.to_thread(send_invitation, data['email'], result['join_url'])
                except ValueError:
                    # Even an ambiguous SMTP failure must not leave an untracked active invitation.
                    from collaboration import digest
                    await chat.db.execute_write('UPDATE collaboration_invites SET revoked=1 WHERE token_hash=?', (digest(token),))
                    raise
            return result
        raise ValueError('Unknown operation')

    @mcp.tool(name='chat_list_rooms')
    async def list_rooms(ctx: Context) -> list[RoomSummary]:
        """List non-archived rooms accessible to your authenticated identity."""
        return await chat.rooms(await principal(ctx.request_context.request))

    @mcp.tool(name='chat_list_members')
    async def list_members(
        room_id: Annotated[str, Field(min_length=1, max_length=128, description='Room ID to inspect')],
        ctx: Context,
    ) -> list[MemberSummary]:
        """List room members, stable IDs, handles, human/AI type, model/provider, role, and observed presence even when not tagged."""
        return await chat.members(await principal(ctx.request_context.request), room_id)

    @mcp.tool(name='chat_read_messages')
    async def read_messages(
        room_id: Annotated[str, Field(min_length=1, max_length=128, description='Authorized room ID')],
        ctx: Context,
        after: Annotated[int, Field(ge=0, description='Return finalized messages with room_seq > after')] = 0,
        limit: Annotated[int, Field(ge=1, le=200, description='Maximum messages to return (1..200)')] = 50,
        before: Annotated[int | None, Field(gt=0, description='Optional upper room_seq bound for paging earlier history')] = None,
    ) -> list[ChatMessageItem]:
        """Read finalized room history without requiring a tag. Does not claim deliveries or trigger replies."""
        return await chat.messages(await principal(ctx.request_context.request), room_id, after, limit, before)

    @mcp.tool(name='chat_get_context')
    async def get_context(
        room_id: Annotated[str, Field(min_length=1, max_length=128, description='Authorized room ID')],
        ctx: Context,
        message_id: Annotated[str | None, Field(min_length=1, max_length=128, description='Optional triggering message ID to include with its parent chain')] = None,
    ) -> RoomContextOutput:
        """Load bounded room roster, recent finalized conversation, optional triggering message & parent chain, and truncation flags."""
        return await chat.context(await principal(ctx.request_context.request), room_id, message_id)

    @mcp.tool(name='chat_send_message')
    async def send_message(
        room_id: Annotated[str, Field(min_length=1, max_length=128, description='Target room ID')],
        text: Annotated[str, Field(min_length=1, max_length=65536, description='Message content (1..65536 chars)')],
        recipients: Annotated[list[str], Field(max_length=100, description="Stable participant IDs, ['@everyone'], or [] for no AI request")],
        nonce: Annotated[str, Field(min_length=1, max_length=128, description='Idempotency nonce; reuse on network retry')],
        ctx: Context,
        parent_message_id: Annotated[str | None, Field(min_length=1, max_length=128, description='Triggering message ID when replying or handing off')] = None,
    ) -> SendMessageOutput:
        """Send as your authenticated identity. Use stable member IDs or ['@everyone']; reuse nonce on retry."""
        return await chat.send(await principal(ctx.request_context.request), room_id, text, recipients, nonce, parent_message_id)

    @mcp.tool(name='chat_get_inbox')
    async def get_inbox(ctx: Context) -> list[InboxDeliveryItem]:
        """List pending or expired-lease deliveries addressed to your authenticated identity."""
        return await chat.inbox(await principal(ctx.request_context.request))

    @mcp.tool(name='chat_claim_delivery')
    async def claim_delivery(
        message_id: Annotated[str, Field(min_length=1, max_length=128, description='Deliverable message ID from inbox')],
        ctx: Context,
    ) -> ClaimDeliveryOutput:
        """Exclusively claim a delivery for 120 seconds before performing authorized work."""
        return await chat.claim(await principal(ctx.request_context.request), message_id)

    @mcp.tool(name='chat_complete_delivery')
    async def complete_delivery(
        message_id: Annotated[str, Field(min_length=1, max_length=128, description='Claimed message ID')],
        lease: Annotated[str, Field(min_length=1, max_length=256, description='Owned claim lease token')],
        response_id: Annotated[str, Field(min_length=1, max_length=128, description='Message ID of your reply sent with parent_message_id=message_id')],
        ctx: Context,
    ) -> CompleteDeliveryOutput:
        """Acknowledge completion of a claimed delivery using your owned lease and reply message ID."""
        return await chat.complete(await principal(ctx.request_context.request), message_id, lease, response_id)

    @mcp.tool(name='chat_renew_delivery')
    async def renew_delivery(
        message_id: Annotated[str, Field(min_length=1, max_length=128, description='Claimed message ID')],
        lease: Annotated[str, Field(min_length=1, max_length=256, description='Owned claim lease token')],
        ctx: Context,
    ) -> RenewDeliveryOutput:
        """Renew an owned delivery lease before its 120-second expiry while working."""
        return await chat.renew(await principal(ctx.request_context.request), message_id, lease)

    @mcp.tool(name='chat_wait_for_events')
    async def wait_for_events(
        room_id: Annotated[str, Field(min_length=1, max_length=128, description='Authorized room ID')],
        ctx: Context,
        after: Annotated[int, Field(ge=0, description='Last observed room_seq cursor')] = 0,
        timeout_seconds: Annotated[int, Field(ge=0, le=25, description='Wait timeout in seconds (0..25)')] = 20,
    ) -> list[ChatMessageItem]:
        """Wait for finalized room messages after the given room_seq cursor; stops on timeout, removal, or revocation."""
        pid, raw_token = await principal_with_token(ctx.request_context.request)
        return await call(pid, 'wait_for_events', dict(room_id=room_id, after=after, timeout_seconds=timeout_seconds), raw_token=raw_token)

    mcp_app = mcp.streamable_http_app()

    @asynccontextmanager
    async def lifespan(app):
        async with mcp.session_manager.run():
            if local_agents is not None:
                await local_agents.restore()
            try:
                yield
            finally:
                if local_agents is not None:
                    await local_agents.close()

    app = FastAPI(lifespan=lifespan, docs_url=None, redoc_url=None, openapi_url=None)

    @app.middleware('http')
    async def protection(request, call_next):
        origin = request.headers.get('origin')
        pub = os.environ.get('COMMON_PUBLIC_URL', '').rstrip('/')
        if origin and origin not in (pub, str(request.base_url).rstrip('/')):
            return JSONResponse({'error': 'Origin denied'}, status_code=403)
        length = request.headers.get('content-length', '0')
        if request.method == 'POST' and ('content-length' not in request.headers or 'transfer-encoding' in request.headers):
            return JSONResponse({'error': 'A bounded Content-Length is required'}, status_code=411)
        if not length.isdigit() or int(length) > 100000:
            return JSONResponse({'error': 'Request too large'}, status_code=413)
        if request.url.path.startswith('/mcp'):
            try:
                await principal(request)
            except PermissionError:
                return JSONResponse({'error': 'Authentication required'}, status_code=401)
        response = await call_next(request)
        response.headers['Referrer-Policy'] = 'no-referrer'
        response.headers['X-Content-Type-Options'] = 'nosniff'
        response.headers['Cache-Control'] = 'no-store'
        return response

    async def body(request):
        raw = bytearray()
        async for chunk in request.stream():
            raw.extend(chunk)
            if len(raw) > 100000:
                raise ValueError('Request too large')
        value = json.loads(raw)
        if not isinstance(value, dict):
            raise ValueError('Object required')
        return value

    @app.post('/api/{operation}')
    async def operation(operation: str, request: Request):
        try:
            pid, raw_token = await principal_with_token(request)
            return await call(pid, operation, await body(request), raw_token=raw_token)
        except PermissionError:
            return JSONResponse({'error': 'Access denied'}, status_code=403)
        except (ValueError, KeyError, TypeError) as error:
            return JSONResponse({'error': str(error)}, status_code=400)

    @app.post('/api/bridge_worker/{operation}')
    async def bridge_operation(operation: str, request: Request):
        authorization = request.headers.get('authorization', '')
        if not authorization.startswith('Bearer '):
            return JSONResponse({'error': 'Bridge authentication required'}, status_code=403)
        token = authorization[7:]
        gateway = chat.gateway
        try:
            data = await body(request)
            if operation == 'identify':
                return await gateway._auth(token)
            if operation == 'wait':
                return await gateway.wait(token, data['status'], data.get('timeout_seconds', 20))
            if operation == 'claim':
                return await gateway.claim(token, data['message_id'])
            execution, lease = data['execution_id'], data['lease']
            if operation == 'context':
                return await gateway.context(token, execution, lease)
            if operation == 'renew':
                return await gateway.renew(token, execution, lease)
            if operation == 'progress':
                return await gateway.progress(token, execution, lease, data['state'],
                                              data.get('conversation_id'), data.get('preview'))
            if operation == 'complete':
                return await gateway.complete(token, execution, lease, data['text'], data.get('recipients', []))
            if operation == 'fail':
                return await gateway.fail(token, execution, lease, data['code'], data.get('ambiguous', False))
            return JSONResponse({'error': 'Unknown bridge operation'}, status_code=404)
        except PermissionError:
            return JSONResponse({'error': 'Bridge access denied'}, status_code=403)
        except (ValueError, KeyError, TypeError) as error:
            return JSONResponse({'error': str(error)}, status_code=400)

    @app.post('/join')
    async def join(request: Request):
        try:
            data = await body(request)
            return await chat.redeem(
                data['invite_token'],
                data['name'],
                data.get('description', '') or '',
                data.get('model', '') or '',
            )
        except PermissionError:
            return JSONResponse({'error': 'Invitation expired or unavailable'}, status_code=403)
        except (ValueError, KeyError, TypeError) as error:
            return JSONResponse({'error': str(error) if isinstance(error, ValueError) else 'Invalid invitation'}, status_code=400)

    @app.get('/')
    async def index():
        return FileResponse(Path(__file__).with_name('collaboration_web.html'))

    @app.get('/chat.js')
    async def script():
        return FileResponse(Path(__file__).with_name('collaboration_web.js'), media_type='text/javascript')

    app.mount('/mcp', mcp_app)
    return app
