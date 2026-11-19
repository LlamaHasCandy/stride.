(()=>{'use strict';
function renderTransfers(parent,state,api){
 const rows=state.activeDownloads||[];if(!rows.length)return;
 const heading=document.createElement('h2');heading.textContent='Transfers';parent.append(heading);const section=api.section(parent);
 for(const item of rows){const active=item.state==='in_progress',resumable=['paused','interrupted'].includes(item.state)&&item.canResume,actions=document.createElement('div');actions.className='actions';
  if(active)actions.append(api.btn('Pause',()=>api.send('download_pause',{value:item.id})));
  if(resumable)actions.append(api.btn('Resume',()=>api.send('download_resume',{value:item.id})));
  if(active||resumable)actions.append(api.btn('Cancel',()=>api.send('download_cancel',{value:item.id})));
  if(item.state==='completed')for(const [label,reveal]of[['Open file',false],['Show in folder',true]])actions.append(api.btn(label,()=>reveal?api.send('download_file',{value:item.id,flag:true}):api.dialog('Open downloaded file?','Windows will open this file in its associated application. Only open files you trust.',{label:'Open file',accept:()=>api.send('download_file',{value:item.id})})));
  if(['completed','cancelled','failed'].includes(item.state))actions.append(api.btn('Dismiss',()=>api.send('download_dismiss',{value:item.id})));
  const title=(item.path||'').split(/[\\/]/).pop()||'Download',description=(item.state||'unknown').replaceAll('_',' ')+' · '+Math.round((item.received||0)/1024)+' KB';const row=api.row(section,title,description,actions);
  if(active){const progress=document.createElement('progress');progress.setAttribute('aria-label',title+' progress');if(item.total>0){progress.max=item.total;progress.value=item.received||0;}row.prepend(progress);}
 }
}
window.StrideDownloads={renderTransfers};})();
