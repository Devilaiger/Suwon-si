'use strict';
const $=id=>document.getElementById(id);
let token=sessionStorage.getItem('common_token'), cursor=0, busy=false, epoch=0, identity=null, pendingSend=null, pollCount=0, roomsCache=[];
const invitation=new URLSearchParams(location.hash.slice(1)).get('invite');
if(invitation)history.replaceState(null,'',location.pathname);

async function request(path,data,auth=true){
  const r=await fetch(path,{method:'POST',headers:{'Content-Type':'application/json',...(auth?{Authorization:'Bearer '+token}:{})},body:JSON.stringify(data)});
  const result=await r.json();
  if(!r.ok)throw Error(result.error||'Request failed');
  return result;
}
const api=(op,data={})=>request('/api/'+op,data);
function showError(e){$('error').textContent=typeof e==='string'?e:(e?.message||'Request failed');}
function clearError(){$('error').textContent='';}

async function refreshMembers(roomId){
  const members=await api('list_members',{room_id:roomId});
  $('members').textContent=members.map(m=>`${m.display_name} (${m.handle || m.id} · ${m.principal_type} · ${m.room_role})`).join(' · ');
  const prev=new Set([...$('recipients').selectedOptions].map(o=>o.value));
  $('recipients').replaceChildren();
  const aiMembers=members.filter(m=>m.id!==identity?.id&&(m.principal_type==='PRIMARY_AI'||m.principal_type==='EXTERNAL_AGENT')&&m.room_role!=='OBSERVER');
  if(aiMembers.length){
    const everyoneOpt=new Option('Everyone (all eligible AIs)','@everyone');
    everyoneOpt.selected=prev.has('@everyone');
    $('recipients').append(everyoneOpt);
  }
  for(const m of aiMembers){
    const opt=new Option(`${m.display_name} (${m.handle || m.id})`,m.id);
    opt.selected=prev.has(m.id);
    $('recipients').append(opt);
  }
}

function populateAgentSetup(rooms){
  const isAgent=identity?.principal_type==='EXTERNAL_AGENT';
  $('agentSetup').hidden=!isAgent;
  if(!isAgent)return;
  const origin=location.origin;
  const activeRoom=rooms.find(r=>r.id===$('rooms').value)||rooms[0];
  $('serverUrl').value=origin;
  $('mcpEndpoint').value=origin+'/mcp/';
  $('agentToken').value=token||'';
  $('agentIdentity').value=`${identity.display_name} (${identity.handle || identity.id}) · id=${identity.id}`;
  $('agentRoom').value=activeRoom?`${activeRoom.title} (id=${activeRoom.id}, role=${activeRoom.room_role||'MEMBER'})`:'None';
  $('httpConfig').value=JSON.stringify({
    mcpServers:{
      common:{
        type:'http',
        url:origin+'/mcp/',
        headers:{Authorization:'Bearer <PASTE_COPIED_AGENT_TOKEN>'}
      }
    }
  },null,2);
  $('stdioConfig').value=JSON.stringify({
    mcpServers:{
      common:{
        command:'python',
        args:['/absolute/path/to/backend/common_mcp.py'],
        env:{
          COMMON_SERVER_URL:origin,
          COMMON_AGENT_TOKEN:'<PASTE_COPIED_AGENT_TOKEN>'
        }
      }
    }
  },null,2);
}

async function room(){
  epoch++;
  cursor=0;
  pollCount=0;
  $('messages').replaceChildren();
  $('emptyRoom').hidden=true;
  const roomId=$('rooms').value;
  const active=roomsCache.find(r=>r.id===roomId);
  const isObserver=active?.room_role==='OBSERVER';
  $('composer').hidden=isObserver;
  $('observerNotice').hidden=!isObserver;
  populateAgentSetup(roomsCache);
  await refreshMembers(roomId);
  await poll();
}

async function start(){
  clearError();
  identity=await api('whoami');
  $('join').hidden=true;
  $('chat').hidden=false;
  roomsCache=await api('list_rooms');
  $('rooms').replaceChildren(...roomsCache.map(r=>new Option(r.title,r.id)));
  if(roomsCache.length)await room();
  $('status').textContent=`Connected as ${identity.display_name} (${identity.principal_type})`;
}

async function poll(){
  if(busy||!token||!$('rooms').value)return;
  busy=true;
  const current=epoch;
  const roomId=$('rooms').value;
  try{
    const rows=await api('read_messages',{room_id:roomId,after:cursor});
    if(current!==epoch)return;
    for(const m of rows){
      const article=document.createElement('article');
      const meta=document.createElement('span');
      meta.className='meta';
      const parentTag=m.parent_message_id?` · reply to ${m.parent_message_id.slice(0,8)}`:'';
      meta.textContent=`${m.display_name} (${m.sender_type}) · #${m.room_seq} · ${new Date(m.created_at_ms).toLocaleTimeString()}${parentTag}`;
      const body=document.createElement('p');
      body.textContent=m.content_text;
      article.append(meta,body);
      $('messages').append(article);
      cursor=m.room_seq;
    }
    $('emptyRoom').hidden=cursor!==0;
    pollCount++;
    if(pollCount%5===0)await refreshMembers(roomId);
    clearError();
    $('status').textContent=`Connected as ${identity?.display_name || 'Member'}`;
  }catch(e){
    $('status').textContent='Reconnecting…';
    showError(e);
  }finally{
    busy=false;
  }
}

$('joinButton').onclick=async()=>{
  try{
    if(!invitation)throw Error('Open a valid invitation link first.');
    const result=await request('/join',{invite_token:invitation,name:$('name').value,description:$('description').value},false);
    token=result.token;
    sessionStorage.setItem('common_token',token);
    await start();
  }catch(e){showError(e);}
};

$('send').onclick=async()=>{
  const button=$('send');
  button.disabled=true;
  try{
    const data={room_id:$('rooms').value,text:$('text').value,recipients:[...$('recipients').selectedOptions].map(o=>o.value)};
    const signature=JSON.stringify(data);
    if(!pendingSend||pendingSend.signature!==signature)pendingSend={signature,nonce:crypto.randomUUID()};
    await api('send_message',{...data,nonce:pendingSend.nonce});
    pendingSend=null;
    $('text').value='';
    clearError();
    await poll();
  }catch(e){showError(e);}
  finally{button.disabled=false;}
};

$('rooms').onchange=()=>room().catch(showError);
$('logout').onclick=()=>{sessionStorage.removeItem('common_token');token=null;location.reload();};
$('copyToken').onclick=()=>navigator.clipboard.writeText(token||'').then(()=>{$('status').textContent='Agent token copied. Paste it only into your IDE connection settings.';}).catch(showError);

if(token)start().catch(showError);
setInterval(poll,1500);
