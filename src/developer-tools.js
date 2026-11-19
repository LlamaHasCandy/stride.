/* Early docked tools backed by real Chromium CDP. No simulated results. */
(()=>{'use strict';let host,body,state,api,selected='elements',last='',expression='';
const el=(tag,text)=>{const n=document.createElement(tag);if(text!==undefined)n.textContent=text;return n;};
function update(next,helpers){api=helpers;state=next;const tools=state.developerTools;
  document.documentElement.style.setProperty('--developer-width',tools?.dock==='right'?'min(420px,42vw)':'0px');document.documentElement.style.setProperty('--developer-height',tools?.dock==='bottom'?'min(300px,45vh)':'0px');
  if(!tools?.dock){host?.remove();host=null;last='';expression='';return;}
  if(!host){host=el('section');host.id='developerTools';host.className='developer-panel';host.setAttribute('aria-label','Stride developer tools');const bar=el('div');bar.className='developer-bar';
    for(const [id,title]of[['elements','Elements'],['console','Console'],['network','Network'],['source','Source'],['performance','Metrics']])bar.append(api.btn(title,()=>{selected=id;last='';draw();if(!['network','source'].includes(id))api.send('devtools_query',{value:id});if(id==='source')api.send('devtools_query',{value:'source'});}));
    const dock=el('select');dock.setAttribute('aria-label','Developer tools dock');for(const[id,title]of[['bottom','Dock bottom'],['right','Dock right']]){const o=el('option',title);o.value=id;dock.append(o);}dock.onchange=()=>api.send('devtools_dock',{value:dock.value});bar.append(dock,api.btn('Detached',()=>api.send('devtools_detach')),api.btn('Close',()=>api.send('devtools_close')));host.append(bar);body=el('div');body.className='developer-body';host.append(body);document.body.append(host);
  }
  host.dataset.dock=tools.dock;host.querySelector('select').value=tools.dock;draw();
}
function draw(){if(!host)return;const tools=state.developerTools,key=JSON.stringify([selected,tools.target,tools.results,tools.network,tools.console]);if(key===last)return;last=key;const previous=body.querySelector('#developerExpression'),focused=previous===document.activeElement,caret=previous?.selectionStart;body.replaceChildren();
  if(!tools.target){body.append(el('p','Open a website to inspect it. Browser internals are excluded.'));return;}
  body.append(el('p','Inspecting tab '+tools.target+'. Early inspection tools; full debugger and device emulation are not implemented.'));
  if(selected==='console'){const form=el('form'),input=el('input');input.id='developerExpression';input.placeholder='JavaScript expression in this website';input.setAttribute('aria-label',input.placeholder);input.maxLength=8192;input.value=expression;input.oninput=()=>expression=input.value;form.append(input,api.btn('Run',()=>{api.send('devtools_query',{value:'console',text:input.value});}));form.onsubmit=e=>{e.preventDefault();api.send('devtools_query',{value:'console',text:input.value});};body.append(form);if(focused){input.focus();input.setSelectionRange(caret??input.value.length,caret??input.value.length);}}
  if(selected==='network'){const table=el('table');for(const item of tools.network||[]){const row=el('tr');for(const value of[item.status,item.type,item.url])row.append(el('td',String(value??'')));table.append(row);}body.append(table);if(!table.children.length)body.append(el('p','Listening for responses in this tab. Reload the page to record its requests.'));return;}
  const value=tools.results?.[selected];const output=el('pre',value===undefined?'Choose a tool or refresh to request live data.':JSON.stringify(value,null,2).slice(0,65536));body.append(output);
  if(selected==='console')for(const entry of tools.console||[])body.append(el('pre',JSON.stringify(entry).slice(0,8192)));
  body.append(api.btn('Refresh',()=>api.send('devtools_query',{value:selected})));
}
window.StrideDeveloperTools={update};})();
