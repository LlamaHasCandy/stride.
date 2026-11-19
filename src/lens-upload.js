/* Runs on the selected provider only; never reads local files or account credentials. */
(async function(settings){
// Mirror Rust's provider route boundary, including during asynchronous waits.
const allowed=()=>{if(location.protocol!=='https:'||(location.port&&location.port!=='443')||!settings.hosts.includes(location.hostname))return false;const path=location.pathname||'/';switch(settings.provider){case'google':return['/','/imghp','/search','/upload','/v3/upload'].includes(path);case'bing':return path==='/images'||path.startsWith('/images/');case'chatgpt':case'grok':return path==='/'||path.startsWith('/c/');case'claude':return path==='/new'||path.startsWith('/chat/');case'gemini':return path==='/app'||path.startsWith('/app/');default:return false;}};if(!allowed())return{status:'wrong-origin'};
const attachmentSelector='img[src^="blob:"],[data-testid="file-thumbnail"],[data-testid*="attachment-preview"],[aria-label*="Remove image"],[aria-label*="Remove file"],.file-preview';
const ai=!['google','bing'].includes(settings.provider),key='__stride_lens_'+settings.token;if(globalThis[key])return{status:'already-dispatched'};
globalThis.__strideLensActive=settings.token;const cancelled=()=>globalThis.__strideLensActive!==settings.token;
const editors={chatgpt:['#prompt-textarea','textarea[placeholder*="Message"]'],claude:['[contenteditable=true].ProseMirror','[contenteditable=true][role=textbox]'],grok:['textarea','[contenteditable=true][role=textbox]'],gemini:['rich-textarea [contenteditable=true]','[contenteditable=true][role=textbox]']};
const find=selectors=>(selectors||[]).map(selector=>document.querySelector(selector)).find(Boolean);let clicked=false;
for(let attempt=0;attempt<100;attempt++){
if(cancelled())return{status:'cancelled'};if(!allowed())return{status:'wrong-origin'};const editor=ai?find(editors[settings.provider]):null;
if(ai&&!editor){await new Promise(resolve=>setTimeout(resolve,150));continue;}
if(ai&&(editor.value||editor.textContent||'').trim())return{status:'draft-present'};
const input=[...document.querySelectorAll('input[type=file]')].find(node=>(/image|png|jpe?g/i.test(node.accept||'')||/encoded_image|imageupload|fileupload/i.test(node.name||node.id||'')||ai&&!node.accept&&(node.id==='upload-files'||node.multiple||node.closest('form')?.contains(editor)))&&(!ai||node.multiple||node.id==='upload-files'||node.closest('form')?.contains(editor)));
if(input){
const composer=ai?(editor.closest('form,[data-composer-surface],.input-area,[data-testid="composer"]')||editor.parentElement):document;const previousAttachments=new Set(composer.querySelectorAll(attachmentSelector));if(ai&&(previousAttachments.size||input.files?.length))return{status:'draft-present'};if(cancelled())return{status:'cancelled'};const binary=atob(settings.image),bytes=new Uint8Array(binary.length);for(let i=0;i<binary.length;i++)bytes[i]=binary.charCodeAt(i);const file=new File([bytes],'Stride Lens.png',{type:'image/png'}),transfer=new DataTransfer();transfer.items.add(file);globalThis[key]=true;input.files=transfer.files;input.dispatchEvent(new Event('input',{bubbles:true}));input.dispatchEvent(new Event('change',{bubbles:true}));bytes.fill(0);
if(!ai)return{status:'dispatched'};
for(let wait=0;wait<100;wait++){
if(cancelled())return{status:'cancelled'};if(!allowed())return{status:'wrong-origin'};
const ready=[...composer.querySelectorAll(attachmentSelector)].find(node=>!previousAttachments.has(node));
if(ready&&!document.querySelector('[role=progressbar]')){
if(cancelled())return{status:'cancelled'};if((editor.value||editor.textContent||'').trim())return{status:'draft-present'};
editor.focus();if(editor.tagName==='TEXTAREA'||editor.tagName==='INPUT'){const descriptor=Object.getOwnPropertyDescriptor(Object.getPrototypeOf(editor),'value');descriptor.set.call(editor,settings.question);editor.dispatchEvent(new Event('input',{bubbles:true}));}else if(!document.execCommand('insertText',false,settings.question)){editor.textContent=settings.question;editor.dispatchEvent(new Event('input',{bubbles:true}));}
await new Promise(resolve=>setTimeout(resolve,250));
const selectors={chatgpt:['button[data-testid="send-button"]','button[aria-label="Send prompt"]'],claude:['button[aria-label="Send Message"]','button[aria-label="Send message"]'],grok:['button[aria-label="Submit"]','button[aria-label="Send message"]','button[type=submit]'],gemini:['button.send-button','button[aria-label="Send message"]','button[aria-label="Send"]']};
if(cancelled())return{status:'cancelled'};if((editor.value||editor.textContent||'').trim()!==settings.question.trim())return{status:'draft-present'};const form=editor.closest('form');const send=(selectors[settings.provider]||[]).map(selector=>selector==='button[type=submit]'&&!form?null:(form||document).querySelector(selector)).find(Boolean);if(send&&!send.disabled&&send.getAttribute('aria-disabled')!=='true'){send.click();return{status:'question-sent'};}return{status:'send-control-unavailable'};
}await new Promise(resolve=>setTimeout(resolve,150));
}return{status:'attachment-not-confirmed'};
}
if(!clicked){const selectors=settings.provider==='google'?['[aria-label="Search by image"]','[data-tooltip="Search by image"]','[aria-label*="Google Lens"]']:settings.provider==='bing'?['#sb_sbi','[aria-label="Search using an image"]','[title="Search using an image"]','[aria-label="Visual Search"]']:['button[aria-label*="Attach"]','button[aria-label*="Add photos"]','button[aria-label*="Add files"]','button[aria-label*="Upload"]','button[data-testid="composer-plus-btn"]'];const button=find(selectors);if(button){button.click();clicked=true;}}
await new Promise(resolve=>setTimeout(resolve,150));
}return{status:ai?'sign-in-or-upload-required':'upload-control-unavailable'};
})(/*LENS_UPLOAD_SETTINGS*/)
