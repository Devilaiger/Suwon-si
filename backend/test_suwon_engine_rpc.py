"""Tests for the built-in engine's gRPC surface."""

import tempfile
import unittest
from pathlib import Path
from unittest.mock import AsyncMock, patch

import grpc

import chat_system_pb2 as pb2
from collaboration import Collaboration
from db import DatabaseManager
from server import ChatOrchestratorService
from suwon_engine.engine import EngineSupervisor


class _Context:
    """A servicer context that records an abort instead of raising."""

    def __init__(self):
        self.code = None
        self.details = None

    async def abort(self, code, details):
        self.code = code
        self.details = details
        raise _Aborted(code, details)


class _Aborted(Exception):
    def __init__(self, code, details):
        super().__init__(details)
        self.code = code
        self.details = details


class HarnessRpcTests(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.db = DatabaseManager(str(Path(self.temp.name) / 'chat.db'))
        await self.db.start()
        self.addAsyncCleanup(self.db.close)
        self.chat = Collaboration(self.db)
        await self.chat.start()
        self.owner = (await self.db.fetch_one("SELECT id FROM participants WHERE handle='@user'"))['id']
        self.engine = EngineSupervisor(self.db, Path(self.temp.name) / 'engine')
        await self.engine.start()
        self.service = ChatOrchestratorService(self.db, None, None, self.owner)
        self.service.engine = self.engine
        self.context = _Context()

    async def test_no_providers_are_listed_before_any_is_configured(self):
        response = await self.service.ListHarnessProviders(pb2.ListHarnessProvidersRequest(),
                                                           self.context)
        self.assertEqual(len(response.providers), 0)

    async def test_a_provider_is_configured_on_its_own(self):
        response = await self.service.UpsertHarnessProvider(pb2.UpsertHarnessProviderRequest(
            provider=pb2.HarnessProvider(
                display_name='Ollama on this machine', api='openai-completions',
                base_url='http://127.0.0.1:11434/v1', models=['gpt-oss:20b'],
                template_key='ollama')), self.context)
        provider = response.provider
        self.assertTrue(provider.id)
        self.assertTrue(provider.route_key.startswith('suwon-ollama'))
        self.assertEqual(list(provider.models), ['gpt-oss:20b'])
        listed = await self.service.ListHarnessProviders(pb2.ListHarnessProvidersRequest(),
                                                        self.context)
        self.assertEqual(len(listed.providers), 1)

    async def test_a_provider_without_models_is_refused(self):
        with self.assertRaises(_Aborted) as caught:
            await self.service.UpsertHarnessProvider(pb2.UpsertHarnessProviderRequest(
                provider=pb2.HarnessProvider(display_name='x', api='openai-completions',
                                             base_url='http://127.0.0.1:1/v1')), self.context)
        self.assertEqual(caught.exception.code, grpc.StatusCode.INVALID_ARGUMENT)

    async def test_an_unsupported_dialect_is_refused(self):
        with self.assertRaises(_Aborted):
            await self.service.UpsertHarnessProvider(pb2.UpsertHarnessProviderRequest(
                provider=pb2.HarnessProvider(display_name='x', api='smoke-signals',
                                             base_url='http://127.0.0.1:1/v1',
                                             models=['m'])), self.context)

    async def test_an_agent_is_configured_and_listed(self):
        provider = await self.service.UpsertHarnessProvider(pb2.UpsertHarnessProviderRequest(
            provider=pb2.HarnessProvider(display_name='Ollama', api='openai-completions',
                                         base_url='http://127.0.0.1:11434/v1',
                                         models=['gpt-oss:20b'], template_key='ollama')),
            self.context)
        agent = await self.service.UpsertHarnessAgent(pb2.UpsertHarnessAgentRequest(
            agent=pb2.HarnessAgent(display_name='Local worker', provider_id=provider.provider.id,
                                   model_id='gpt-oss:20b', workspace_path=self.temp.name,
                                   instructions='be brief', skills=['common-chat'],
                                   tool_allowlist=['fs_read'], approval_policy='ask')), self.context)
        self.assertTrue(agent.agent.id)
        listed = await self.service.ListHarnessAgents(pb2.ListHarnessAgentsRequest(), self.context)
        self.assertEqual(len(listed.agents), 1)
        self.assertEqual(list(listed.agents[0].skills), ['common-chat'])
        self.assertEqual(list(listed.agents[0].tool_allowlist), ['fs_read'])

    async def test_an_agent_with_an_unsupported_approval_policy_is_refused(self):
        provider = await self.service.UpsertHarnessProvider(pb2.UpsertHarnessProviderRequest(
            provider=pb2.HarnessProvider(display_name='Ollama', api='openai-completions',
                                         base_url='http://127.0.0.1:11434/v1',
                                         models=['gpt-oss:20b'], template_key='ollama')),
            self.context)
        with self.assertRaises(_Aborted):
            await self.service.UpsertHarnessAgent(pb2.UpsertHarnessAgentRequest(
                agent=pb2.HarnessAgent(display_name='x', provider_id=provider.provider.id,
                                       model_id='gpt-oss:20b', workspace_path=self.temp.name,
                                       approval_policy='sometimes')), self.context)

    async def test_a_provider_used_by_an_agent_cannot_be_deleted(self):
        provider = await self.service.UpsertHarnessProvider(pb2.UpsertHarnessProviderRequest(
            provider=pb2.HarnessProvider(display_name='Ollama', api='openai-completions',
                                         base_url='http://127.0.0.1:11434/v1',
                                         models=['gpt-oss:20b'], template_key='ollama')),
            self.context)
        await self.service.UpsertHarnessAgent(pb2.UpsertHarnessAgentRequest(
            agent=pb2.HarnessAgent(display_name='Worker', provider_id=provider.provider.id,
                                   model_id='gpt-oss:20b', workspace_path=self.temp.name)),
            self.context)
        with self.assertRaises(_Aborted):
            await self.service.DeleteHarnessProvider(
                pb2.DeleteHarnessProviderRequest(provider_id=provider.provider.id), self.context)

    async def test_a_run_for_an_unknown_agent_is_refused(self):
        with self.assertRaises(_Aborted) as caught:
            await self.service.StartHarnessRun(pb2.StartHarnessRunRequest(
                agent_id='nope', prompt='hello'), self.context)
        self.assertEqual(caught.exception.code, grpc.StatusCode.INVALID_ARGUMENT)

    async def test_a_model_can_start_and_continue_a_session_without_a_saved_agent(self):
        provider = (await self.service.UpsertHarnessProvider(pb2.UpsertHarnessProviderRequest(
            provider=pb2.HarnessProvider(
                display_name='Fixture provider', api='openai-completions',
                base_url='http://127.0.0.1:9999/v1', models=['m1'],
            )), self.context)).provider
        listing = await self.service.ListHarnessAgents(pb2.ListHarnessAgentsRequest(), self.context)
        self.assertFalse(listing.agents)
        workspace = Path(listing.default_workspace_path)
        self.assertTrue(workspace.is_absolute() and workspace.is_dir())
        for model, path in [('unconfigured', ''), ('m1', 'relative')]:
            with self.subTest(model=model, path=path), self.assertRaises(_Aborted):
                await self.service.StartHarnessRun(pb2.StartHarnessRunRequest(
                    prompt='First prompt', launch=pb2.HarnessSessionLaunch(
                        provider_id=provider.id, model_id=model, workspace_path=path,
                    )), self.context)

        with patch('suwon_engine.engine.EngineProcess') as process:
            connection = AsyncMock()
            connection.closed.is_set = lambda: False
            async def request(method, params):
                if method == 'session/wait':
                    process.call_args.kwargs['on_notification']('session.event', {
                        'sessionId': params['sessionId'],
                        'event': {'type': 'assistant/message',
                                  'data': {'message': {'content': 'Fixture reply'}}},
                    })
                return {'messageId': 'fixture-message'}
            connection.request.side_effect = request
            process.return_value.start = AsyncMock(return_value=connection)
            first = await self.service.StartHarnessRun(pb2.StartHarnessRunRequest(
                prompt='First prompt', launch=pb2.HarnessSessionLaunch(
                    provider_id=provider.id, model_id='m1',
                )), self.context)
            settled = await self.engine.wait_for_run(first.run.id, timeout=5)
            self.assertEqual(settled['result_text'], 'Fixture reply')
            self.assertEqual(first.agent.display_name, 'Standard mode')
            self.assertEqual(Path(first.agent.workspace_path), workspace)
            self.assertEqual(first.run.agent_id, first.agent.id)
            self.assertEqual(first.agent.id, await self.engine.store.resolve_solo_agent(
                self.owner, provider.id, 'm1', workspace.as_posix(), 10))
            follow_up = await self.service.StartHarnessRun(pb2.StartHarnessRunRequest(
                agent_id=first.agent.id, prompt='Follow-up', resume=True, session_id=first.run.session_id,
            ), self.context)
            settled = await self.engine.wait_for_run(follow_up.run.id, timeout=5)
            self.assertEqual(settled['state'], 'COMPLETED')
            self.assertEqual(follow_up.run.session_id, first.run.session_id)
            self.assertEqual(follow_up.run.engine_session_id, first.run.engine_session_id)
            connection.request.assert_any_await('session/prompt', {
                'sessionId': first.run.engine_session_id,
                'contentBlocks': [{'type': 'text', 'text': 'Follow-up'}],
            })
            custom_workspace = Path(self.temp.name) / 'Project'
            custom_workspace.mkdir()
            custom = await self.service.StartHarnessRun(pb2.StartHarnessRunRequest(
                prompt='Another workspace', launch=pb2.HarnessSessionLaunch(
                    provider_id=provider.id, model_id='m1', workspace_path=str(custom_workspace),
                )), self.context)
            settled = await self.engine.wait_for_run(custom.run.id, timeout=5)
            self.assertEqual(settled['state'], 'COMPLETED')
            self.assertNotEqual(custom.agent.id, first.agent.id)
            self.assertEqual(Path(custom.agent.workspace_path), custom_workspace)
            self.assertEqual(custom.agent.display_name, first.agent.display_name)
            with self.assertRaises(ValueError):
                await self.engine.start_run(self.owner, first.agent.id, 'Room prompt', scope='ROOM')
            with self.assertRaises(_Aborted):
                await self.service.DeleteHarnessAgent(
                    pb2.DeleteHarnessAgentRequest(agent_id=first.agent.id), self.context)
            self.engine._hosts.clear()

    async def test_continuing_a_selected_session_reuses_its_own_engine_session(self):
        provider = (await self.service.UpsertHarnessProvider(pb2.UpsertHarnessProviderRequest(
            provider=pb2.HarnessProvider(
                display_name='Local', api='openai-completions',
                base_url='http://127.0.0.1:9999/v1', models=['m1'],
            )), self.context)).provider
        agent = (await self.service.UpsertHarnessAgent(pb2.UpsertHarnessAgentRequest(
            agent=pb2.HarnessAgent(display_name='Worker', provider_id=provider.id,
                                   model_id='m1', workspace_path=self.temp.name)),
            self.context)).agent
        store = self.engine.store
        workspace = Path(self.temp.name).resolve().as_posix()
        old = await store.bind_session(self.owner, agent.id, 'STANDALONE', None,
                                       'old-engine-session', provider.route_key, 'm1', workspace, 1)
        newest = await store.bind_session(self.owner, agent.id, 'STANDALONE', None,
                                          'new-engine-session', provider.route_key, 'm1', workspace, 2)
        foreign = await store.bind_session(self.owner, agent.id, 'ROOM', None,
                                           'room-engine-session', provider.route_key, 'm1', workspace, 3)

        for session_id, resume in [(foreign, True), (old, False), ('unknown', True)]:
            with self.subTest(session_id=session_id, resume=resume), self.assertRaises(_Aborted):
                await self.service.StartHarnessRun(pb2.StartHarnessRunRequest(
                    agent_id=agent.id, prompt='follow-up', resume=resume, session_id=session_id,
                ), self.context)

        for requested_id, expected_id, engine_id in [
            (old, old, 'old-engine-session'),
            ('', newest, 'new-engine-session'),
        ]:
            with self.subTest(session_id=requested_id), patch('suwon_engine.engine.EngineProcess') as process:
                connection = AsyncMock()
                connection.request.return_value = {'messageId': 'test-message'}
                process.return_value.start = AsyncMock(return_value=connection)
                response = await self.service.StartHarnessRun(pb2.StartHarnessRunRequest(
                    agent_id=agent.id, prompt='follow-up', resume=True, session_id=requested_id,
                ), self.context)
                self.assertEqual(response.run.session_id, expected_id)
                self.assertEqual(response.run.engine_session_id, engine_id)
                connection.request.assert_any_await('session/resume', {'sessionId': engine_id})
                task = self.engine._tasks.get(response.run.id)
                if task:
                    await task
                connection.request.assert_any_await('session/prompt', {
                    'sessionId': engine_id, 'contentBlocks': [{'type': 'text', 'text': 'follow-up'}],
                })
                self.engine._hosts.clear()

    async def test_no_runs_are_listed_before_any_run_starts(self):
        listed = await self.service.ListHarnessRuns(pb2.ListHarnessRunsRequest(), self.context)
        self.assertEqual(len(listed.runs), 0)

    async def test_an_unknown_run_is_refused(self):
        with self.assertRaises(_Aborted):
            await self.service.GetHarnessRun(pb2.GetHarnessRunRequest(run_id='nope'), self.context)


if __name__ == '__main__':
    unittest.main()
