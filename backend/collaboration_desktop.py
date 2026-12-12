"""Local operator adapter for the existing desktop provider executors."""
from collaboration import now_ms


async def external_delivery_diagnostics(chat, owner, room):
    """Inspect queued external work with the same room authority as desktop dispatch."""
    return await chat.db.fetch_all('''SELECT d.message_id,d.recipient_id,p.provider_kind,d.state,
      MAX(0,?-m.created_at_ms) AS age_ms,'external_provider_excluded' AS desktop_dispatch
      FROM collaboration_deliveries d JOIN messages m ON m.id=d.message_id
      JOIN participants p ON p.id=d.recipient_id JOIN rooms r ON r.id=m.room_id
      JOIN room_participants operator ON operator.room_id=m.room_id
      WHERE m.room_id=? AND operator.participant_id=? AND operator.room_role IN ('OWNER','MODERATOR')
        AND r.is_archived=0 AND p.provider_kind IN ('MCP','REMOTE')
        AND d.state IN ('pending','claimed')
      ORDER BY m.room_seq,d.recipient_id LIMIT 100''', (now_ms(), room, owner))


async def poll_desktop(chat, owner, supported, leases, include_expired=False):
    if not isinstance(supported, list) or len(supported) > 256 or not all(isinstance(x, str) for x in supported):
        raise ValueError('Invalid desktop providers')
    if not isinstance(leases, list) or len(leases) > 128:
        raise ValueError('Invalid leases')
    if not all(isinstance(item, dict) and all(isinstance(item.get(k), str) for k in ('message_id', 'participant_id', 'lease')) for item in leases):
        raise ValueError('Invalid lease fields')

    async def authorized(target, room):
        return await chat.db.fetch_one('''SELECT p.id FROM participants p
          JOIN room_participants target ON target.participant_id=p.id
          JOIN room_participants operator ON operator.room_id=target.room_id
          WHERE p.id=? AND target.room_id=? AND operator.participant_id=?
          AND operator.room_role IN ('OWNER','MODERATOR') AND target.room_role!='OBSERVER'
          AND p.is_active=1 AND p.principal_type IN ('PRIMARY_AI','EXTERNAL_AGENT')
          AND p.provider_kind NOT IN ('MCP','REMOTE')''', (target, room, owner))

    expired_leases = []
    for item in leases:
        row = await chat.db.fetch_one('SELECT room_id FROM messages WHERE id=?', (item.get('message_id'),))
        if row and await authorized(item.get('participant_id'), row['room_id']):
            try:
                await chat.renew(item['participant_id'], item['message_id'], item['lease'])
            except (ValueError, PermissionError):
                expired_leases.append({'message_id': item['message_id'], 'participant_id': item['participant_id']})
        else:
            expired_leases.append({'message_id': item['message_id'], 'participant_id': item['participant_id']})

    work = None
    if supported:
        rows = await chat.db.fetch_all('''SELECT d.message_id,d.recipient_id,m.room_id,m.room_seq,m.sender_id,
          m.parent_message_id,m.content_text,r.title,r.max_consecutive_agent_hops,
          COALESCE(json_extract(m.metadata_json,'$.handoff_depth'),0) AS handoff_depth
          FROM collaboration_deliveries d JOIN messages m ON m.id=d.message_id JOIN rooms r ON r.id=m.room_id
          WHERE r.is_archived=0 AND m.status='COMPLETED'
          AND COALESCE(json_extract(m.metadata_json,'$.desktop_dispatched'),0)=0
          AND (d.state='pending' OR (d.state='claimed' AND d.lease_until_ms<?))
          ORDER BY m.created_at_ms ASC LIMIT 100''', (now_ms(),))
        for row in rows:
            target = row['recipient_id']
            if target not in supported or not await authorized(target, row['room_id']):
                continue
            try:
                lease = await chat.claim(target, row['message_id'])
            except (ValueError, PermissionError):
                continue
            context = await chat.context(owner, row['room_id'], message_id=row['message_id'])
            work = dict(row, lease=lease['lease'], context=context)
            break

    if include_expired:
        return {'work': work, 'expired_leases': expired_leases}
    return work
