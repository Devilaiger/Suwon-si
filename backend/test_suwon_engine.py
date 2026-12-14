"""Tests for the Suwon-si built-in engine layer.

These cover the parts that do not need a model: the provider catalog, the
composition overlay, the wire client, the admission rules, the storage and
the result correlation. The live engine turn is exercised by the manual
acceptance run recorded in the feature record, not here.
"""

import asyncio
import json
import os
import tempfile
import unittest
from pathlib import Path

from collaboration import Collaboration
from db import DatabaseManager
from suwon_engine import providers
from suwon_engine.engine import EngineSupervisor, args_hash, canonical_args, risk_tier_for
from suwon_engine.patch import render_patch
from suwon_engine.processes import resolve_engine_root
from suwon_engine.protocol import SdkConnection, SdkError
from suwon_engine.store import COMPLETED, QUEUED, RUNNING


class ProviderCatalogTests(unittest.TestCase):
    def test_every_provider_is_configured_on_its_own(self):
        keys = [template.key for template in providers.ALL_TEMPLATES]
        self.assertEqual(len(keys), len(set(keys)), 'provider keys must be unique')
        for template in providers.ALL_TEMPLATES:
            self.assertIn(template.api, providers.SUPPORTED_APIS)
            self.assertTrue(template.display_name)
        for expected in ('llama-cpp', 'lm-studio', 'ollama', 'vllm', 'sglang', 'mlx-lm',
                         'docker-model-runner', 'lemonade', 'unsloth-desktop', 'draw-things',
                         'deepseek', 'anthropic', 'openai', 'gemini', 'openrouter'):
            self.assertIn(expected, keys, f'{expected} must be configurable separately')

    def test_routes_are_namespaced(self):
        self.assertTrue(providers.route_key('ollama').startswith(providers.ROUTE_PREFIX))
        self.assertNotEqual(providers.route_key('ollama'), providers.route_key('lm-studio'))

    def test_credential_variable_carries_a_key_marker(self):
        name = providers.credential_env('lm-studio')
        self.assertIn('KEY', name)
        self.assertRegex(name, r'^[A-Z0-9_]+$')

    def test_a_route_declares_its_own_dialect_endpoint_and_models(self):
        route = providers.ProviderRoute(
            provider_id='local-one', display_name='Local', api=providers.API_OPENAI_COMPLETIONS,
            base_url='http://127.0.0.1:9999/v1', models=['m1', 'm2'])
        rows = providers.provider_patch_rows([route])
        self.assertEqual(len(rows), 1)
        config = rows[0]['config']
        self.assertEqual(config['provider'], route.effective_route)
        self.assertEqual(config['api'], providers.API_OPENAI_COMPLETIONS)
        self.assertEqual(config['baseURL'], 'http://127.0.0.1:9999/v1')
        self.assertEqual([model['id'] for model in config['models']], ['m1', 'm2'])
        self.assertEqual(config['apiKeyEnv'], route.credential_env)

    def test_an_incomplete_route_is_refused(self):
        route = providers.ProviderRoute(
            provider_id='x', display_name='X', api=providers.API_OPENAI_COMPLETIONS,
            base_url='', models=[])
        problems = providers.validate_provider(route)
        self.assertTrue(any('endpoint' in problem for problem in problems))
        self.assertTrue(any('model' in problem for problem in problems))
        self.assertEqual(providers.provider_patch_rows([route]), [])

    def test_unknown_dialect_is_refused(self):
        route = providers.ProviderRoute(
            provider_id='x', display_name='X', api='smoke-signals',
            base_url='http://127.0.0.1:1/v1', models=['m'])
        self.assertTrue(any('dialect' in problem for problem in providers.validate_provider(route)))


class PatchTests(unittest.TestCase):
    def test_package_names_are_quoted(self):
        rendered = render_patch([{'insert': [{'id': 'x', 'name': '@deepseek-ai/dsh-llm-pi-ai/provider'}]}])
        self.assertIn('name: "@deepseek-ai/dsh-llm-pi-ai/provider"', rendered)

    def test_a_row_keeps_its_nesting(self):
        rendered = render_patch([{'id': 'sandbox-policy',
                                  'config': {'mode': 'workspace-write', 'workspaceRoot': 'C:/w'}}])
        self.assertIn('- id: sandbox-policy', rendered)
        self.assertIn('  config:', rendered)
        self.assertIn('    mode: workspace-write', rendered)

    def test_model_identifiers_with_colons_are_quoted(self):
        rendered = render_patch([{'insert': [{
            'id': 'p', 'name': '@deepseek-ai/dsh-llm-pi-ai/provider',
            'config': {'provider': 'suwon-x', 'apiKeyEnv': 'SUWON_LLM_KEY_X',
                       'models': [{'id': 'gpt-oss:20b'}]}}]}])
        self.assertIn('- id: "gpt-oss:20b"', rendered)


class WireTests(unittest.IsolatedAsyncioTestCase):
    """The client half of the engine's newline-delimited JSON-RPC wire."""

    async def asyncSetUp(self):
        self.received = []
        self.server_responses = []
        self.server = await asyncio.start_server(self._serve, '127.0.0.1', 0)
        self.port = self.server.sockets[0].getsockname()[1]
        self.reader, self.writer = await asyncio.open_connection('127.0.0.1', self.port)
        self.notifications = []
        self.server_requests = []

        async def on_notification(method, params):
            self.notifications.append((method, params))

        async def on_server_request(method, params):
            self.server_requests.append((method, params))
            return {'outcome': 'allowed-once'}

        self.connection = SdkConnection(self.reader, self.writer,
                                        on_server_request=on_server_request,
                                        on_notification=on_notification)
        await self.connection.start()

    async def asyncTearDown(self):
        await self.connection.close()
        try:
            self.writer.close()
            await self.writer.wait_closed()
        except Exception:
            pass
        self.server.close()
        await self.server.wait_closed()

    async def _serve(self, reader, writer):
        while True:
            line = await reader.readline()
            if not line:
                break
            message = json.loads(line.decode())
            self.received.append(message)
            if 'method' not in message:
                # A response frame. The server does not answer responses.
                continue
            method = message['method']
            if method == 'garbage':
                writer.write(b'not json\n')
                await writer.drain()
            if method == 'ask':
                writer.write((json.dumps({'jsonrpc': '2.0', 'id': 'srv-1', 'method': 'approval/request',
                                          'params': {'toolName': 'fs_read'}}) + '\n').encode())
                await writer.drain()
            response = {'jsonrpc': '2.0', 'id': message['id']}
            if method == 'boom':
                response['error'] = {'code': -32000, 'message': 'no'}
            else:
                response['result'] = {'echo': message.get('params', {})}
            writer.write((json.dumps(response) + '\n').encode())
            await writer.drain()

    async def test_request_returns_the_result(self):
        result = await self.connection.request('session/prompt', {'sessionId': 's'})
        self.assertEqual(result, {'echo': {'sessionId': 's'}})
        self.assertEqual(self.received[0]['method'], 'session/prompt')

    async def test_an_error_response_rejects(self):
        with self.assertRaises(SdkError) as caught:
            await self.connection.request('boom')
        self.assertEqual(caught.exception.code, -32000)

    async def test_the_server_may_ask_while_a_request_is_pending(self):
        result = await self.connection.request('ask')
        self.assertEqual(result, {'echo': {}})
        self.assertEqual(self.server_requests[0][0], 'approval/request')

    async def test_a_malformed_line_does_not_break_the_connection(self):
        result = await self.connection.request('garbage', {'sessionId': 's'})
        self.assertEqual(result, {'echo': {'sessionId': 's'}})


class EngineStoreTests(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.db = DatabaseManager(str(Path(self.temp.name) / 'chat.db'))
        await self.db.start()
        self.addAsyncCleanup(self.db.close)
        self.chat = Collaboration(self.db)
        await self.chat.start()
        self.owner = (await self.db.fetch_one("SELECT id FROM participants WHERE handle='@user'"))['id']
        self.supervisor = EngineSupervisor(self.db)

    async def test_the_engine_tables_exist_after_the_migration(self):
        for table in ('harness_providers', 'harness_agents', 'harness_sessions', 'harness_runs',
                      'harness_tool_calls', 'harness_tool_approvals'):
            row = await self.db.fetch_one(
                "SELECT name FROM sqlite_master WHERE type='table' AND name=?", (table,))
            self.assertIsNotNone(row, table)

    async def test_a_provider_and_agent_round_trip(self):
        route = providers.ProviderRoute(
            provider_id='local-one', display_name='Local one',
            api=providers.API_OPENAI_COMPLETIONS, base_url='http://127.0.0.1:9999/v1',
            models=['m1'])
        provider_id = await self.supervisor.store.create_provider(self.owner, route, 1)
        loaded = await self.supervisor.store.get_provider(provider_id)
        self.assertEqual(loaded.base_url, 'http://127.0.0.1:9999/v1')
        self.assertEqual(loaded.model_ids(), ['m1'])

        agent_id = await self.supervisor.store.create_agent(self.owner, {
            'display_name': 'Worker', 'provider_id': provider_id, 'model_id': 'm1',
            'workspace_path': self.temp.name, 'instructions': 'be brief',
            'skills': ['common-chat'], 'tool_allowlist': ['fs_read'], 'approval_policy': 'ask',
        }, 1)
        agent = await self.supervisor.store.get_agent(agent_id)
        self.assertEqual(agent['skills'], ['common-chat'])
        self.assertEqual(agent['tool_allowlist'], ['fs_read'])
        self.assertTrue(agent['enabled'])

    async def test_a_credential_is_never_stored_in_the_database(self):
        route = providers.ProviderRoute(
            provider_id='hosted', display_name='Hosted', api=providers.API_ANTHROPIC_MESSAGES,
            base_url='https://api.example.com', models=['m1'], credential_ref='common-llm-hosted')
        await self.supervisor.store.create_provider(self.owner, route, 1)
        rows = await self.db.fetch_all('SELECT * FROM harness_providers')
        blob = json.dumps(rows, default=str)
        self.assertIn('common-llm-hosted', blob)
        self.assertNotIn('sk-', blob)

    async def test_new_and_continued_sessions_preserve_run_history(self):
        route = providers.ProviderRoute(
            provider_id='local-one', display_name='Local one',
            api=providers.API_OPENAI_COMPLETIONS, base_url='http://127.0.0.1:9999/v1', models=['m1'])
        provider_id = await self.supervisor.store.create_provider(self.owner, route, 1)
        agent_id = await self.supervisor.store.create_agent(self.owner, {
            'display_name': 'Worker', 'provider_id': provider_id, 'model_id': 'm1',
            'workspace_path': self.temp.name}, 1)
        first = await self.supervisor.store.bind_session(self.owner, agent_id, 'STANDALONE', None,
                                                         'engine-1', 'suwon-local-one', 'm1',
                                                         self.temp.name, 1)
        run = await self.supervisor.store.create_run(self.owner, agent_id, first, COMPLETED, 'trace-1', 1)
        resumed = await self.supervisor.store.bind_session(self.owner, agent_id, 'STANDALONE', None,
                                                           'engine-1', 'suwon-local-one', 'm1',
                                                           self.temp.name, 2)
        self.assertEqual(resumed, first)
        second = await self.supervisor.store.bind_session(self.owner, agent_id, 'STANDALONE', None,
                                                          'engine-2', 'suwon-local-one', 'm1',
                                                          self.temp.name, 3)
        binding = await self.supervisor.store.get_session_for_scope(
            self.owner, agent_id, 'STANDALONE', None)
        self.assertEqual(binding['engine_session_id'], 'engine-2')
        self.assertEqual(binding['id'], second)
        self.assertEqual((await self.supervisor.store.get_run(run))['session_id'], first)

    async def test_run_state_and_listing(self):
        route = providers.ProviderRoute(
            provider_id='local-one', display_name='Local one',
            api=providers.API_OPENAI_COMPLETIONS, base_url='http://127.0.0.1:9999/v1', models=['m1'])
        provider_id = await self.supervisor.store.create_provider(self.owner, route, 1)
        agent_id = await self.supervisor.store.create_agent(self.owner, {
            'display_name': 'Worker', 'provider_id': provider_id, 'model_id': 'm1',
            'workspace_path': self.temp.name}, 1)
        session_id = await self.supervisor.store.bind_session(
            self.owner, agent_id, 'STANDALONE', None, 'engine-1', 'suwon-local-one', 'm1',
            self.temp.name, 1)
        run_id = await self.supervisor.store.create_run(
            self.owner, agent_id, session_id, QUEUED, 'trace-1', 1, prompt_text='hello')
        self.assertEqual((await self.supervisor.store.get_run(run_id))['state'], QUEUED)
        await self.supervisor.store.set_run_state(run_id, RUNNING, 2)
        await self.supervisor.store.set_run_state(run_id, COMPLETED, 3, result_text='done')
        run = await self.supervisor.store.get_run(run_id)
        self.assertEqual(run['state'], COMPLETED)
        self.assertEqual(run['result_text'], 'done')
        self.assertEqual(len(await self.supervisor.store.list_runs(self.owner)), 1)


class AdmissionTests(unittest.IsolatedAsyncioTestCase):
    """A run is refused before any engine is started."""

    async def asyncSetUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.db = DatabaseManager(str(Path(self.temp.name) / 'chat.db'))
        await self.db.start()
        self.addAsyncCleanup(self.db.close)
        self.chat = Collaboration(self.db)
        await self.chat.start()
        self.owner = (await self.db.fetch_one("SELECT id FROM participants WHERE handle='@user'"))['id']
        self.supervisor = EngineSupervisor(self.db)
        route = providers.ProviderRoute(
            provider_id='local-one', display_name='Local one',
            api=providers.API_OPENAI_COMPLETIONS, base_url='http://127.0.0.1:9999/v1', models=['m1'])
        self.provider_id = await self.supervisor.store.create_provider(self.owner, route, 1)
        self.agent_id = await self.supervisor.store.create_agent(self.owner, {
            'display_name': 'Worker', 'provider_id': self.provider_id, 'model_id': 'm1',
            'workspace_path': self.temp.name}, 1)

    async def test_an_unknown_agent_is_refused(self):
        with self.assertRaises(LookupError):
            await self.supervisor.start_run(self.owner, 'nope', 'hello')

    async def test_a_disabled_agent_is_refused(self):
        await self.supervisor.store.update_agent(self.agent_id, {
            'display_name': 'Worker', 'provider_id': self.provider_id, 'model_id': 'm1',
            'workspace_path': self.temp.name, 'enabled': False}, 2)
        with self.assertRaises(PermissionError):
            await self.supervisor.start_run(self.owner, self.agent_id, 'hello')

    async def test_an_empty_prompt_is_refused(self):
        with self.assertRaises(ValueError):
            await self.supervisor.start_run(self.owner, self.agent_id, '   ')

    async def test_a_missing_workspace_is_refused(self):
        await self.supervisor.store.update_agent(self.agent_id, {
            'display_name': 'Worker', 'provider_id': self.provider_id, 'model_id': 'm1',
            'workspace_path': str(Path(self.temp.name) / 'gone')}, 2)
        with self.assertRaises(ValueError):
            await self.supervisor.start_run(self.owner, self.agent_id, 'hello')

    async def test_a_provider_without_models_is_refused(self):
        await self.supervisor.store.update_provider(self.provider_id, providers.ProviderRoute(
            provider_id='local-one', display_name='Local one',
            api=providers.API_OPENAI_COMPLETIONS, base_url='http://127.0.0.1:9999/v1', models=[]), 2)
        with self.assertRaises(ValueError):
            await self.supervisor.start_run(self.owner, self.agent_id, 'hello')


class ResultCorrelationTests(unittest.TestCase):
    """The root result comes from committed events, not from the receipt."""

    class _Host:
        def __init__(self, events):
            self.events = {'s': events}

        def root_messages(self, session_id):
            return [event for event in self.events[session_id] if event.get('type') == 'assistant/message']

        def turn_failure(self, session_id):
            for event in reversed(self.events[session_id]):
                if event.get('type') != 'turn/end':
                    continue
                reason = (event.get('data') or {}).get('reason') or {}
                if reason.get('kind') in (None, 'completed'):
                    return ''
                if reason.get('kind') == 'error':
                    error = reason.get('error') or {}
                    return str(error.get('message') or 'failed')
                return f'The turn ended as {reason.get("kind")}'
            return ''

    def test_the_last_committed_message_is_the_root_result(self):
        host = self._Host([
            {'type': 'assistant/message', 'data': {'turn': 1, 'message': {
                'role': 'assistant', 'content': [{'type': 'text', 'text': 'first'}]}}},
            {'type': 'assistant/message', 'data': {'turn': 2, 'message': {
                'role': 'assistant', 'content': [
                    {'type': 'reasoning', 'text': 'thinking'},
                    {'type': 'text', 'text': 'second'}]}}},
        ])
        text, interrupted, failure = EngineSupervisor._root_result(host, 's')
        self.assertEqual(text, 'second')
        self.assertFalse(interrupted)
        self.assertEqual(failure, '')

    def test_an_interrupted_message_is_reported(self):
        host = self._Host([{'type': 'assistant/message', 'data': {
            'interrupted': True, 'message': {'content': [{'type': 'text', 'text': 'partial'}]}}}])
        text, interrupted, failure = EngineSupervisor._root_result(host, 's')
        self.assertTrue(interrupted)
        self.assertEqual(text, 'partial')
        self.assertEqual(failure, '')

    def test_no_committed_message_yields_no_text(self):
        host = self._Host([{'type': 'step/end', 'data': {}}])
        self.assertEqual(EngineSupervisor._root_result(host, 's'), ('', False, ''))

    def test_a_failed_turn_reports_the_engine_failure(self):
        host = self._Host([
            {'type': 'assistant/message', 'data': {'turn': 1, 'message': {'content': 'Previous answer'}}},
            {'type': 'assistant/attempt', 'data': {'turn': 2, 'stream': []}},
            {'type': 'turn/end', 'data': {'turn': 2, 'reason': {
                'kind': 'error', 'error': {'message': 'the provider refused the request'}}}},
        ])
        text, interrupted, failure = EngineSupervisor._root_result(host, 's')
        self.assertEqual(text, '')
        self.assertFalse(interrupted)
        self.assertIn('the provider refused the request', failure)


class PolicyTests(unittest.TestCase):
    def test_arguments_are_hashed_the_way_approvals_bind(self):
        self.assertEqual(canonical_args({'b': 1, 'a': 2}), '{"a":2,"b":1}')
        self.assertEqual(args_hash({'a': 2, 'b': 1}), args_hash({'b': 1, 'a': 2}))
        self.assertNotEqual(args_hash({'a': 1}), args_hash({'a': 2}))

    def test_an_unknown_tool_is_privileged(self):
        self.assertEqual(risk_tier_for('fs_read'), 'TIER_0_READ_SAFE')
        self.assertEqual(risk_tier_for('shell_write'), 'TIER_2_PRIVILEGED')


class CredentialIsolationTests(unittest.TestCase):
    """A provider secret reaches the engine and nothing else."""

    def _supervisor(self):
        supervisor = EngineSupervisor.__new__(EngineSupervisor)
        return supervisor

    def test_a_keyless_openai_route_receives_a_placeholder_not_the_host_key(self):
        route = providers.ProviderRoute(
            provider_id='local-one', display_name='Local one',
            api=providers.API_OPENAI_COMPLETIONS, base_url='http://127.0.0.1:9999/v1',
            models=['m1'])
        env = self._supervisor()._credentials(route)
        self.assertEqual(env[route.credential_env], providers.LOCAL_PLACEHOLDER_CREDENTIAL)
        self.assertNotIn('OPENAI_API_KEY', env)

    def test_a_route_that_needs_a_real_credential_receives_nothing_without_one(self):
        route = providers.ProviderRoute(
            provider_id='hosted', display_name='Hosted',
            api=providers.API_ANTHROPIC_MESSAGES, base_url='https://api.example.com',
            models=['m1'])
        self.assertEqual(self._supervisor()._credentials(route), {})

    def test_the_engine_environment_drops_the_hosts_own_api_keys(self):
        from unittest.mock import patch
        from suwon_engine.processes import EngineLaunch, EngineProcess
        host_keys = {
            'OPENAI_API_KEY': 'host-openai',
            'ANTHROPIC_API_KEY': 'host-anthropic',
            'DEEPSEEK_API_KEY': 'host-deepseek',
        }
        with patch.dict(os.environ, host_keys, clear=False):
            launch = EngineLaunch(workspace=Path(self.temp_name()), home=Path(self.temp_name()))
            env = EngineProcess(launch)._environment()
        for name, value in host_keys.items():
            self.assertNotIn(name, env, f'{name} must not reach the engine')

    def test_the_credential_variable_name_is_scrubbed_by_name(self):
        route = providers.ProviderRoute(
            provider_id='local-one', display_name='Local one',
            api=providers.API_OPENAI_COMPLETIONS, base_url='http://127.0.0.1:9999/v1',
            models=['m1'])
        self.assertIn('KEY', route.credential_env)

    @staticmethod
    def temp_name():
        import tempfile
        return tempfile.mkdtemp()


class EngineLayoutTests(unittest.TestCase):
    def test_the_bundled_engine_is_resolvable(self):
        root = resolve_engine_root()
        self.assertTrue(root.is_dir(), root)
        self.assertTrue((root / 'package.json').is_file())

    def test_the_optional_dialect_set_matches_the_catalog(self):
        self.assertIn('google-generative-ai', providers.SUPPORTED_APIS)
        self.assertIn('anthropic-messages', providers.SUPPORTED_APIS)


if __name__ == '__main__':
    unittest.main()
