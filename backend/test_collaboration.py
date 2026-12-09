import asyncio
import tempfile
import unittest
from pathlib import Path
from db import DatabaseManager
from collaboration import Collaboration

class CollaborationTests(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        self.tmp=tempfile.TemporaryDirectory()
        self.db=DatabaseManager(str(Path(self.tmp.name)/'chat.db'))
        await self.db.start()
        self.chat=Collaboration(self.db)
        await self.chat.start()
        self.owner=(await self.db.fetch_one("SELECT id FROM participants WHERE handle='@user'"))['id']
        self.room='room-global-control'

    async def asyncTearDown(self):
        await self.db.close()
        self.tmp.cleanup()

    async def join(self,name='Coder',role='MEMBER',kind='EXTERNAL_AGENT'):
        inv=await self.chat.invite(self.owner,self.room,role,kind)
        return await self.chat.redeem(inv['invite_token'],name)

    async def test_two_way_handoff_context_and_nonce(self):
        a,b=await self.join('Grok'),await self.join('Coder')
        msg=await self.chat.send(self.owner,self.room,'hello',['@everyone'],'one')
        self.assertEqual(len(await self.chat.inbox(a['participant_id'])),1)
        claim=await self.chat.claim(a['participant_id'],msg['message_id'])
        reply=await self.chat.send(a['participant_id'],self.room,'Implement this',[b['participant_id']],'two',msg['message_id'])
        await self.chat.complete(a['participant_id'],msg['message_id'],claim['lease'],reply['message_id'])
        self.assertEqual(await self.chat.inbox(a['participant_id']),[])
        self.assertEqual(len(await self.chat.inbox(b['participant_id'])),2)
        ctx=await self.chat.context(b['participant_id'],self.room)
        self.assertEqual(len(ctx['members']),3)
        self.assertEqual(ctx['messages'][-1]['content_text'],'Implement this')
        duplicate=await self.chat.send(self.owner,self.room,'hello',['@everyone'],'one')
        self.assertTrue(duplicate['duplicate'])
        self.assertEqual(duplicate['message_id'],msg['message_id'])

    async def test_desktop_saved_message_routes_without_duplicate_or_impersonation(self):
        agent=await self.join()
        mid,_,_=await self.db.insert_message(self.room,self.owner,'HUMAN','desktop hello','trace')
        await self.chat.route_local_message(self.owner,self.room,mid,'desktop hello',[agent['participant_id']])
        await self.chat.route_local_message(self.owner,self.room,mid,'desktop hello',[agent['participant_id']])
        self.assertEqual(len(await self.chat.inbox(agent['participant_id'])),1)
        count=await self.db.fetch_one('SELECT COUNT(*) n FROM messages WHERE room_id=?',(self.room,))
        self.assertEqual(count['n'],1)
        with self.assertRaises(ValueError):
            await self.chat.route_local_message(agent['participant_id'],self.room,mid,'desktop hello',[])

    async def test_identity_observer_invite_replay_and_revocation(self):
        inv=await self.chat.invite(self.owner,self.room,'OBSERVER')
        user=await self.chat.redeem(inv['invite_token'],'Observer')
        self.assertEqual(await self.chat.authenticate(user['token']),user['participant_id'])
        with self.assertRaises(PermissionError): await self.chat.redeem(inv['invite_token'],'Another')
        with self.assertRaises(PermissionError): await self.chat.send(user['participant_id'],self.room,'x',[],'x')
        with self.assertRaises(PermissionError): await self.chat.invite(user['participant_id'],self.room)
        await self.db.execute_write('UPDATE collaboration_credentials SET revoked=1 WHERE participant_id=?',(user['participant_id'],))
        with self.assertRaises(PermissionError): await self.chat.authenticate(user['token'])

    async def test_claim_exclusion_and_room_isolation(self):
        user=await self.join()
        msg=await self.chat.send(self.owner,self.room,'task',[user['participant_id']],'x')
        results=await asyncio.gather(*(self.chat.claim(user['participant_id'],msg['message_id']) for _ in range(2)),return_exceptions=True)
        self.assertEqual(sum(isinstance(r,dict) for r in results),1)
        await self.db.execute_write('DELETE FROM room_participants WHERE participant_id=?',(user['participant_id'],))
        self.assertEqual(await self.chat.inbox(user['participant_id']),[])
        with self.assertRaises(PermissionError): await self.chat.messages(user['participant_id'],self.room)

    async def test_remote_human_is_not_seeded_as_owner(self):
        user=await self.join('Remote','MEMBER','HUMAN')
        await self.db._seed_defaults()
        row=await self.db.require_member(self.room,user['participant_id'])
        self.assertEqual(row['room_role'],'MEMBER')

    async def test_launch_room_repair_preserves_other_authority_and_observers(self):
        human = await self.join('Remote moderator', 'MEMBER', 'HUMAN')
        await self.db.execute_write("UPDATE rooms SET metadata_json=json_object('owner_id',?) WHERE id=?",
                                    (self.owner, self.room))
        await self.db.execute_write("UPDATE room_participants SET room_role='MODERATOR' WHERE room_id=? AND participant_id=?",
                                    (self.room, human['participant_id']))
        await self.db.execute_write("UPDATE room_participants SET room_role='MEMBER' WHERE room_id=? AND participant_id=?",
                                    (self.room, self.owner))
        await self.chat.start()
        self.assertEqual((await self.db.require_member(self.room,self.owner))['room_role'], 'MEMBER')
        self.assertEqual((await self.db.require_member(self.room,human['participant_id']))['room_role'], 'MODERATOR')

        await self.db.execute_write("UPDATE room_participants SET room_role='MEMBER' WHERE room_id=? AND participant_id=?",
                                    (self.room, human['participant_id']))
        await self.db.execute_write("UPDATE room_participants SET room_role='OBSERVER' WHERE room_id=? AND participant_id=?",
                                    (self.room, self.owner))
        await self.chat.start()
        self.assertEqual((await self.db.require_member(self.room,self.owner))['room_role'], 'OBSERVER')
        self.assertEqual((await self.db.require_member(self.room,human['participant_id']))['room_role'], 'MEMBER')

    async def test_saved_provider_reply_routes_mentions_once(self):
        provider=await self.join('Web provider')
        coder=await self.join('Coder')
        await self.db.execute_write("UPDATE participants SET provider_kind='WEB' WHERE id=?",(provider['participant_id'],))
        handle=(await self.db.fetch_one('SELECT handle FROM participants WHERE id=?',(coder['participant_id'],)))['handle']
        root=await self.chat.send(self.owner,self.room,'start',[],'root')
        reply=await self.chat.send(provider['participant_id'],self.room,'Please implement this '+handle,[],'reply',root['message_id'])
        routed=await self.chat.route_local_reply(self.owner,reply['message_id'])
        self.assertFalse(routed['duplicate'])
        self.assertTrue((await self.chat.route_local_reply(self.owner,reply['message_id']))['duplicate'])
        self.assertEqual(len(await self.chat.inbox(coder['participant_id'])),1)

        with self.assertRaises(PermissionError):
            await self.chat.route_local_reply(coder['participant_id'],reply['message_id'])
        quote=await self.chat.send(provider['participant_id'],self.room,'```'+handle+'```\n> '+handle,[],'quoted',root['message_id'])
        await self.chat.route_local_reply(self.owner,quote['message_id'])
        self.assertEqual(len(await self.chat.inbox(coder['participant_id'])),1)

    async def test_desktop_claim_and_complete_remote_handoff(self):
        from collaboration_desktop import poll_desktop
        local=await self.join('Local model');remote=await self.join('Remote coder')
        await self.db.execute_write("UPDATE participants SET provider_kind='LOCAL' WHERE id=?",(local['participant_id'],))
        root=await self.chat.send(self.owner,self.room,'start',[],'root')
        incoming=await self.chat.send(remote['participant_id'],self.room,'please help',[local['participant_id']],'handoff',root['message_id'])
        work=await poll_desktop(self.chat,self.owner,[local['participant_id']],[])
        self.assertEqual(work['message_id'],incoming['message_id'])
        self.assertIsNone(await poll_desktop(self.chat,self.owner,[local['participant_id']],[]))
        reply=await self.chat.send(local['participant_id'],self.room,'done',[],'done',incoming['message_id'])
        with self.assertRaises(ValueError): await self.chat.route_local_reply(self.owner,reply['message_id'],'wrong')
        await self.chat.route_local_reply(self.owner,reply['message_id'],work['lease'])
        self.assertEqual(await self.chat.inbox(local['participant_id']),[])
        # A desktop must never take over an MCP client's identity, even if requested.
        await self.chat.send(self.owner,self.room,'coder task',[remote['participant_id']],'next')
        self.assertIsNone(await poll_desktop(self.chat,self.owner,[remote['participant_id']],[]))

    async def test_handoff_budget(self):
        user=await self.join()
        await self.db.execute_write('UPDATE rooms SET max_consecutive_agent_hops=1 WHERE id=?',(self.room,))
        root=await self.chat.send(self.owner,self.room,'start',[],'1')
        reply=await self.chat.send(user['participant_id'],self.room,'reply',[],'2',root['message_id'])
        with self.assertRaises(ValueError):
            await self.chat.send(user['participant_id'],self.room,'loop',[],'3',reply['message_id'])

    async def test_everyone_filters_humans_observers_sender_and_streaming_history(self):
        human=await self.join('Guest','MEMBER','HUMAN')
        obs_ai=await self.join('Silent AI','OBSERVER','EXTERNAL_AGENT')
        a=await self.join('Alpha AI')
        b=await self.join('Beta AI')
        stream_id,_,_=await self.db.insert_message(self.room,a['participant_id'],'EXTERNAL_AGENT','... thinking ...','s1',status='STREAMING')
        visible=await self.chat.messages(a['participant_id'],self.room)
        self.assertNotIn(stream_id,[m['id'] for m in visible])
        # Human @everyone delivers to all active non-observer AIs (Alpha + Beta), excluding human & observer
        root=await self.chat.send(self.owner,self.room,'human ping',['@everyone'],'ev-0')
        self.assertEqual(set(root['recipient_ids']),{a['participant_id'],b['participant_id']})
        # AI @everyone requires triggering parent_message_id and excludes sender, humans, and observers
        sent=await self.chat.send(a['participant_id'],self.room,'agent broadcast',['@everyone'],'ev-1',root['message_id'])
        self.assertEqual(set(sent['recipient_ids']),{b['participant_id']})
        self.assertEqual(len(await self.chat.inbox(a['participant_id'])),1)
        self.assertEqual(await self.chat.inbox(human['participant_id']),[])
        self.assertEqual(await self.chat.inbox(obs_ai['participant_id']),[])
        self.assertEqual(len(await self.chat.inbox(b['participant_id'])),2)

    async def test_context_parent_chain_pagination_and_ambiguous_mentions(self):
        a=await self.join('Reviewer')
        b=await self.join('Reviewer Two')
        await self.db.execute_write("UPDATE participants SET display_name='Reviewer' WHERE id=?",(b['participant_id'],))
        c=await self.join('Planner')
        m1=await self.chat.send(self.owner,self.room,'step 1',[],'n1')
        m2=await self.chat.send(c['participant_id'],self.room,'step 2',[],'n2',m1['message_id'])
        m3=await self.chat.send(a['participant_id'],self.room,'step 3',[b['participant_id']],'n3',m2['message_id'])
        # Ambiguous bare display name / unknown target rejected on send
        with self.assertRaises(ValueError):
            await self.chat.send(self.owner,self.room,'who',['unknown-id'],'n-bad')
        with self.assertRaises(ValueError):
            await self.chat.send(self.owner,self.room,'dup',['Reviewer'],'n-dup')
        # Mismatched nonce replay rejected
        with self.assertRaises(ValueError):
            await self.chat.send(self.owner,self.room,'modified text',[],'n1')
        # Context with message_id returns ordered parent chain and triggers
        ctx=await self.chat.context(b['participant_id'],self.room,message_id=m3['message_id'])
        self.assertEqual(ctx['triggering_message']['id'],m3['message_id'])
        self.assertEqual([m['id'] for m in ctx['parent_chain']],[m1['message_id'],m2['message_id']])
        self.assertFalse(ctx['history_is_truncated'])
        self.assertEqual(ctx['total_messages'],3)
        page=await self.chat.messages(b['participant_id'],self.room,limit=1,before=ctx['latest_room_seq'])
        self.assertEqual(len(page),1)
        self.assertEqual(page[0]['id'],m2['message_id'])

    async def test_handoff_routing_errors_and_presence_observations(self):
        from collaboration_desktop import poll_desktop
        grok=await self.join('Grok')
        r1=await self.join('Code Agent')
        r2=await self.join('Code Agent Two')
        await self.db.execute_write("UPDATE participants SET display_name='Code Agent' WHERE id=?",(r2['participant_id'],))
        await self.db.execute_write("UPDATE participants SET provider_kind='GROK' WHERE id=?",(grok['participant_id'],))
        self.chat.observe(r1['participant_id'],waiter_delta=1)
        try:
            roster=await self.chat.members(self.owner,self.room)
            by_id={m['id']:m for m in roster}
            self.assertEqual(by_id[r1['participant_id']]['presence'],'active_waiter')
            self.assertEqual(by_id[r2['participant_id']]['presence'],'not_observed')
        finally:
            self.chat.observe(r1['participant_id'],waiter_delta=-1)
        root=await self.chat.send(self.owner,self.room,'go',[grok['participant_id']],'h-root')
        poll=await poll_desktop(self.chat,self.owner,[grok['participant_id']],[],include_expired=True)
        self.assertIsNotNone(poll['work'])
        # Reply with unknown HANDOFF target surfaces routing_error without failing save or creating bogus deliveries
        bad=await self.chat.send(grok['participant_id'],self.room,'Summary.\nHANDOFF: @nobody',[],'h-bad',root['message_id'])
        res=await self.chat.route_local_reply(self.owner,bad['message_id'],poll['work']['lease'])
        self.assertIsNotNone(res['routing_error'])
        self.assertEqual(await self.chat.inbox(r1['participant_id']),[])
        self.assertEqual(await self.chat.inbox(r2['participant_id']),[])
        # Revocation blocks member immediately and clears pending work
        await self.chat.send(self.owner,self.room,'pending',[r1['participant_id']],'h-pend')
        rev=await self.chat.revoke_agent(self.owner,self.room,r1['participant_id'])
        self.assertTrue(rev['removed'])
        self.assertTrue(rev['revoked'])
        self.assertEqual(await self.chat.inbox(r1['participant_id']),[])
        with self.assertRaises(PermissionError):
            await self.chat.members(r1['participant_id'],self.room)

if __name__=='__main__': unittest.main()
