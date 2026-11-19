/* Stride's new tab is part of the trusted shell, never an additional WebView. */
(() => {
  'use strict';
  const defaults = () => ({kind:'default',color:'#101722',gradient:'midnight',asset:null,position:'center',fit:'cover',dim:0,blur:0,gradient_start:'#102638',gradient_end:'#487483',gradient_angle:135,search_style:'pill',search_width:440,show_favorites:true,show_search:true,favorite_style:'comfortable'});
  const gradients = {
    midnight:'linear-gradient(135deg,#0b1423,#243750)',
    glacier:'linear-gradient(135deg,#102638,#487483)',
    slate:'linear-gradient(135deg,#141c26,#485566)',
    dusk:'linear-gradient(135deg,#151b30,#51435e)'
  };
  const engines = {google:'Google',bing:'Bing',duckduckgo:'DuckDuckGo'};
  let host, api, state, stage, search, favorites, panel, modal, draft, upload, preview, error, applyButton;
  let cleanDraft='',favoritesKey='', drawer=false, uploading=false, wasBusy=false, uploadGeneration=0, returnFocus;
  function node(tag,text,cls) { const n=document.createElement(tag); if(text!==undefined)n.textContent=text; if(cls)n.className=cls; return n; }
  function button(text,action,cls) { const b=node('button',text,cls); b.type='button'; b.onclick=action; return b; }
  function glyph(name) { return api.icon(name); }
  function announce(text) { error.textContent=text; }
  function assetUrl(asset) { return asset && /^[a-f0-9-]+\.(png|jpg|webp)$/.test(asset)?'http://stride-ui.shell/background/'+asset:null; }
  function background(target,a,image) {
    const source=a.kind==='default'?window.STRIDE_WALLPAPER||'http://stride-ui.shell/default-wallpaper.png':image||assetUrl(a.asset);
    target.dataset.background=a.kind==='default'?'wallpaper':a.kind;if(target===stage)host.dataset.background=target.dataset.background;target.style.backgroundColor=a.kind==='default'?'var(--bg)':a.kind==='solid'?a.color:'#101722';
    target.style.backgroundImage=(a.kind==='image'||a.kind==='default')&&source?'url("'+source+'")':a.kind==='gradient'?(a.gradient==='custom'?'linear-gradient('+a.gradient_angle+'deg,'+a.gradient_start+','+a.gradient_end+')':gradients[a.gradient]||gradients.midnight):'none';
    target.style.backgroundSize=a.fit==='contain'?'contain':'cover';
    target.style.backgroundPosition=a.position||'center';
    target.style.backgroundRepeat='no-repeat';if(target===stage||target.classList.contains('ntp-preview-wallpaper'))target.style.filter='blur('+Math.min(20,Math.max(0,a.blur||0))+'px)';
    target.style.setProperty('--ntp-dim',String(Math.min(0.85,Math.max(0,a.dim))));
  }
  function trap(e,root) {
    if(e.key==='Escape') { e.preventDefault(); e.stopPropagation(); if(drawer)requestClose();else close(); return; }
    if(e.key==='Tab') {
      const fields=[...root.querySelectorAll('button,input,select')].filter(n=>!n.hidden&&!n.disabled&&n.type!=='hidden'&&n.getClientRects().length);
      if(fields.length) { e.preventDefault(); e.stopPropagation(); const at=fields.indexOf(document.activeElement); fields[(at+(e.shiftKey?-1:1)+fields.length)%fields.length].focus(); }
    }
  }
  function close() {
    uploadGeneration++; uploading=false; drawer=false; draft=null; upload=null;
    if(panel)panel.hidden=true; if(modal)modal.hidden=true;
    if(stage&&state){background(stage,state.newTab||defaults());appearance(state.newTab||defaults());}
    returnFocus?.focus();
  }
  function favoriteEditor(favorite) {
    close(); returnFocus=document.activeElement; api.closeOverlays();
    modal.hidden=false; const box=modal.firstChild; box.replaceChildren();
    box.append(node('h2',favorite?'Edit favorite':'Add favorite'));
    const title=node('input'),url=node('input'); title.value=favorite?.title||''; title.maxLength=64;
    url.value=favorite?.url||''; url.placeholder='https://example.com'; url.required=true;
    title.setAttribute('aria-label','Favorite name'); url.setAttribute('aria-label','Favorite website');
    const label=(text,input)=>{const l=node('label',text);l.append(input);box.append(l);};
    label('Name',title); label('Website',url);
    const issue=node('p','','ntp-error');issue.setAttribute('role','status');box.append(issue);
    const form=node('form');box.append(form);
    const controls=node('div',undefined,'ntp-actions');
    if(favorite) {
      const order=node('div',undefined,'ntp-order');
      const at=state.favorites.findIndex(f=>f.id===favorite.id);
      const move=(offset)=>{const other=state.favorites[at+offset];if(other)api.send('favorite_move',{id:favorite.id,other:other.id});close();};
      const earlier=button('Move earlier',()=>move(-1)),later=button('Move later',()=>move(1));earlier.disabled=at===0;later.disabled=at===state.favorites.length-1;
      order.append(earlier,later);box.append(order);
      controls.append(button('Remove',()=>{api.send('favorite_remove',{id:favorite.id});close();},'ntp-remove'));
    }
    const save=button('Save',()=>{},'ntp-primary');save.type='submit';
    controls.append(button('Cancel',close),save); form.append(controls);
    form.onsubmit=e=>{
      e.preventDefault();
      try {
        const value=url.value.trim();const parsed=new URL(value.includes('://')?value:'https://'+value);
        if(!['http:','https:'].includes(parsed.protocol)||!parsed.hostname||parsed.username||parsed.password)throw Error();
        api.send('favorite_save',{value:JSON.stringify({id:favorite?.id||0,title:title.value.trim(),url:parsed.href})});close();
      } catch {issue.textContent='Enter a valid http:// or https:// website address.';url.focus();}
    };
    // Inputs live above the form so Enter also submits consistently in WebView2.
    for(const input of [title,url])input.onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();form.onsubmit(e);}};
    modal.onkeydown=e=>trap(e,box);queueMicrotask(()=>title.focus());
  }
  function drawFavorites() {
    favorites.replaceChildren();
    for(const f of state.favorites||[]) {
      const tile=node('div',undefined,'ntp-tile'); tile.draggable=true;
      const open=button('',()=>api.send('navigate',{value:f.url}),'ntp-favorite');open.title=f.title+'\n'+f.url;
      const frame=node('span',undefined,'ntp-favicon');const img=node('img');img.alt='';img.loading='lazy';img.referrerPolicy='no-referrer';
      try {const u=new URL(f.url);img.src=u.origin+'/favicon.ico';}catch{}
      img.onerror=()=>frame.replaceChildren(glyph('grid'));
      frame.append(img);open.append(frame,node('span',f.title,'ntp-favorite-title'));
      const edit=button('',()=>favoriteEditor(f),'ntp-edit');edit.append(glyph('menu'));edit.title='Edit '+f.title;edit.setAttribute('aria-label','Edit '+f.title);
      tile.append(open,edit); tile.oncontextmenu=e=>{e.preventDefault();favoriteEditor(f);};
      tile.ondragstart=e=>{e.dataTransfer.setData('application/x-stride-favorite',String(f.id));e.dataTransfer.effectAllowed='move';};
      tile.ondragover=e=>{e.preventDefault();e.dataTransfer.dropEffect='move';};
      tile.ondrop=e=>{e.preventDefault();const id=Number(e.dataTransfer.getData('application/x-stride-favorite'));if(id&&id!==f.id)api.send('favorite_move',{id,other:f.id});};
      favorites.append(tile);
    }
    if((state.favorites||[]).length<48){const add=button('',()=>favoriteEditor(),'ntp-add');add.append(glyph('plus'),node('span','Add shortcut'));favorites.append(add);}
  }
  function control(label,element) {element.setAttribute('aria-label',label);const l=node('label',label,'ntp-control');l.append(element);panel.firstChild.append(l);return element;}
  function select(options,value,change) {const s=node('select');for(const [id,label] of options){const o=node('option',label);o.value=id;s.append(o);}s.value=value;s.onchange=()=>{change(s.value);paintDraft();};return s;}
  function paintDraft() {
    background(preview,draft,upload);const wall=preview.querySelector('.ntp-preview-wallpaper');if(wall)background(wall,draft,upload);background(stage,draft,upload);appearance(draft);paintPreview();
    applyButton.disabled=uploading||state.newTabBusy||(draft.kind==='image'&&!upload&&!draft.asset)||[...panel.querySelectorAll('[data-color-hex]')].some(input=>!/^#[0-9a-f]{6}$/i.test(input.value));const dirty=panel.querySelector('.ntp-dirty');if(dirty)dirty.textContent=hasUnsaved()?'Unapplied changes':'Changes preview here. Apply to save.';
  }
  function appearance(a){a={...defaults(),...a};const color=a.kind==='solid'?a.color:null;const rgb=color&&/^#[0-9a-f]{6}$/i.test(color)?[1,3,5].map(at=>parseInt(color.slice(at,at+2),16)/255*(1-Math.min(.85,Math.max(0,a.dim||0)))).map(v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4):null;const light=!!rgb&&(rgb[0]*.2126+rgb[1]*.7152+rgb[2]*.0722)>.3;host.dataset.ntpContrast=light?'light':'dark';if(preview)preview.style.color=light?'#142030':'#f0f5fc';host.dataset.searchStyle=a.search_style;host.dataset.favoriteStyle=a.favorite_style;host.style.setProperty('--search-width',a.search_width+'px');favorites.hidden=!a.show_favorites;search.form.hidden=!a.show_search;}
  function openCustomizer() {
    api.closeOverlays(); returnFocus=document.activeElement; drawer=true; draft={...defaults(),...state.newTab};cleanDraft=JSON.stringify(draft);upload=null;
    const box=panel.firstChild;box.replaceChildren();panel.hidden=false;
    const head=node('div',undefined,'ntp-panel-head');head.append(node('h2','Customize new tab'));
    const exit=button('',requestClose);exit.append(glyph('close'));exit.setAttribute('aria-label','Close customization');head.append(exit);box.append(head);
    box.append(node('p',state.private?'Preview changes. Apply for this private window only.':'Changes preview immediately. Apply changes saves them to this profile; Cancel discards them.','ntp-note'));
    preview=node('div',undefined,'ntp-preview');preview.append(node('span','stride.'),node('div','Search or enter a website','ntp-preview-search'));box.append(preview);
    control('Background',select([['default','Stride wallpaper'],['solid','Solid color'],['gradient','Gradient'],['image','Your image']],draft.kind,v=>draft.kind=v));
    const color=node('input');color.type='color';color.value=draft.color;color.oninput=()=>{draft.color=color.value;draft.kind='solid';mode.value='solid';paintDraft();};control('Solid color',color);
    const mode=box.querySelector('select');
    const swatches=node('div',undefined,'ntp-gradients');for(const [id,style] of Object.entries(gradients)){const b=button(id[0].toUpperCase()+id.slice(1),()=>{draft.kind='gradient';draft.gradient=id;mode.value='gradient';paintDraft();});b.style.backgroundImage=style;swatches.append(b);}box.append(swatches);
        box.append(node('h3','Create a gradient','ntp-subheading'));
    for(const [key,label] of [['gradient_start','First color'],['gradient_end','Second color']]){const input=node('input');input.type='color';input.value=draft[key];input.oninput=()=>{draft[key]=input.value;draft.kind='gradient';draft.gradient='custom';mode.value='gradient';paintDraft();};control(label,input);}
    const angle=node('input');angle.type='range';angle.min='0';angle.max='360';angle.value=String(draft.gradient_angle);angle.oninput=()=>{draft.gradient_angle=Number(angle.value);draft.kind='gradient';draft.gradient='custom';mode.value='gradient';paintDraft();};control('Gradient angle',angle);
    const file=node('input');file.id='backgroundUpload';file.type='file';file.accept='image/png,image/jpeg,image/webp';file.setAttribute('aria-label','Upload background image');
    file.onchange=()=>{
      const chosen=file.files?.[0];if(!chosen)return;const generation=++uploadGeneration;
      if(chosen.size>6291456){announce('Choose an image smaller than 6 MB.');file.value='';return;}
      if(!['image/png','image/jpeg','image/webp'].includes(chosen.type)){announce('Choose a PNG, JPEG or WebP image.');file.value='';return;}
      uploading=true;paintDraft();announce('Reading image…');
      const reader=new FileReader();reader.onerror=()=>{if(generation!==uploadGeneration)return;uploading=false;announce('This image could not be read.');paintDraft();};
      reader.onload=()=>{if(generation!==uploadGeneration)return;const image=new Image();image.onerror=()=>{if(generation!==uploadGeneration)return;uploading=false;announce('This file could not be decoded as an image.');paintDraft();};image.onload=()=>{
        if(generation!==uploadGeneration)return;uploading=false;
        if(image.naturalWidth*image.naturalHeight>32000000){announce('Choose an image with fewer than 32 million pixels.');paintDraft();return;}
        upload=String(reader.result);draft.kind='image';mode.value='image';announce('Image ready to preview.');paintDraft();
      };image.src=String(reader.result);};reader.readAsDataURL(chosen);
    };control('Upload image · PNG, JPEG or WebP · up to 6 MB',file);
    control('Image position',select([['center','Center'],['top','Top'],['bottom','Bottom'],['left','Left'],['right','Right']],draft.position,v=>draft.position=v));
    control('Image fit',select([['cover','Cover'],['contain','Contain']],draft.fit,v=>draft.fit=v));
    const dim=node('input');dim.type='range';dim.min='0';dim.max='85';dim.value=String(Math.round(draft.dim*100));const output=node('output',dim.value+'%');
    dim.oninput=()=>{draft.dim=Number(dim.value)/100;output.textContent=dim.value+'%';paintDraft();};const dimLabel=control('Background dimming',dim);dimLabel.parentNode.append(output);
        box.append(node('h3','Search & shortcuts','ntp-subheading'));
    control('Search visibility',select([['show','Show search bar'],['hide','Hide search bar']],draft.show_search?'show':'hide',v=>draft.show_search=v==='show'));control('Search field',select([['classic','Classic'],['minimal','Minimal'],['pill','Soft rounded']],draft.search_style,v=>draft.search_style=v));
    control('Search width',select([['440','Compact'],['600','Standard'],['720','Wide']],String(draft.search_width),v=>draft.search_width=Number(v)));
    control('Favorites',select([['show','Show shortcuts'],['hide','Hide shortcuts']],draft.show_favorites?'show':'hide',v=>draft.show_favorites=v==='show'));
    control('Shortcut spacing',select([['comfortable','Comfortable'],['compact','Compact']],draft.favorite_style,v=>draft.favorite_style=v));
    const reset=button('Reset new tab to defaults',()=>{api.dialog('Reset new tab?','Reset the background, search appearance and favorites for this profile? Saved bookmarks stay.',{label:'Reset new tab',accept:()=>api.send('newtab_reset',{flag:true})});},'ntp-restore');box.append(reset);
    box.append(button('Restore default',()=>{draft=defaults();upload=null;uploadGeneration++;uploading=false;openDraftReset();},'ntp-restore'));
    error=node('p','','ntp-error');error.setAttribute('role','status');box.append(error);
    const foot=node('div',undefined,'ntp-panel-foot');applyButton=button('Apply changes',()=>{
      if(uploading||state.newTabBusy)return;wasBusy=true;applyButton.disabled=true;
      api.send('newtab_apply',{value:JSON.stringify({appearance:draft,image:draft.kind==='image'?upload:null})});
    },'ntp-primary');foot.append(button('Cancel',close),applyButton);box.append(foot);
    panel.onkeydown=e=>trap(e,box);panel.onclick=e=>{if(e.target===panel)requestClose();};organizeEditor(box);paintDraft();queueMicrotask(()=>exit.focus());
  }
  function hasUnsaved(){return drawer&&(!!upload||!!draft&&JSON.stringify(draft)!==cleanDraft);}
  function requestClose(){if(!hasUnsaved()){close();return;}const box=panel.firstChild;if(box.querySelector('.ntp-unsaved'))return;const confirm=node('section',undefined,'ntp-unsaved');confirm.setAttribute('role','alertdialog');confirm.setAttribute('aria-label','Discard unapplied changes?');confirm.append(node('h3','Discard unapplied changes?'),node('p','Your saved new-tab appearance has not changed.'),button('Keep editing',()=>{confirm.remove();box.querySelector('button')?.focus();}),button('Discard changes',close,'ntp-primary'));box.append(confirm);confirm.querySelector('button').focus();}
  function paintPreview(){if(!preview)return;preview.dataset.searchStyle=draft.search_style;const input=preview.querySelector('.ntp-preview-search');input.hidden=!draft.show_search;input.style.width=Math.min(88,draft.search_width/8)+'%';input.style.borderRadius=draft.search_style==='pill'?'40px':draft.search_style==='minimal'?'2px':'7px';input.style.borderWidth=draft.search_style==='minimal'?'0 0 1px':'1px';const shortcuts=preview.querySelector('.ntp-preview-shortcuts');if(shortcuts){shortcuts.hidden=!draft.show_favorites;shortcuts.dataset.spacing=draft.favorite_style;}}
  function organizeEditor(box){
    const children=[...box.children],head=box.querySelector('.ntp-panel-head'),note=box.querySelector('.ntp-note'),foot=box.querySelector('.ntp-panel-foot');
    const workspace=node('div',undefined,'ntp-editor-workspace'),nav=node('nav',undefined,'ntp-editor-nav'),controls=node('div',undefined,'ntp-editor-controls'),view=node('aside',undefined,'ntp-editor-preview');nav.setAttribute('aria-label','Customization categories');view.append(node('h3','Live preview'),preview,node('p','Your new tab, with current layout and favorites.','ntp-note'));workspace.append(nav,controls,view);
    const categories=['Backgrounds','Colors & Gradients','Search & Layout','Shortcuts','Advanced'],sections=categories.map(title=>{const section=node('section',undefined,'ntp-editor-category');section.dataset.category=title;section.append(node('h3',title));controls.append(section);const tab=button(title,()=>{sections.forEach((section,index)=>{section.hidden=index!==categories.indexOf(title);nav.children[index].setAttribute('aria-selected',String(!section.hidden));});});tab.setAttribute('role','tab');nav.append(tab);return section;});nav.setAttribute('role','tablist');
    const categoryFor=child=>{const title=child.firstChild?.nodeType===Node.TEXT_NODE?child.firstChild.textContent:child.textContent;if(child.classList.contains('ntp-gradients')||title==='Solid color'||title==='First color'||title==='Second color'||title==='Gradient angle'||title==='Create a gradient')return 1;if(['Search visibility','Search field','Search width'].includes(title))return 2;if(['Favorites','Shortcut spacing','Search & shortcuts'].includes(title))return 3;if(title==='Background'||child.querySelector('#backgroundUpload'))return 0;return 4;};
    for(const child of children)if(![head,note,foot,preview,error].includes(child))sections[categoryFor(child)].append(child);
    const presets=node('div',undefined,'ntp-background-presets');const wallpaper=button('Stride wallpaper',()=>{draft.kind='default';draft.asset=null;upload=null;box.querySelector('[aria-label="Background"]').value='default';paintDraft();});wallpaper.style.backgroundImage='url("'+(window.STRIDE_WALLPAPER||'http://stride-ui.shell/default-wallpaper.png')+'")';presets.append(wallpaper);for(const appearance of state.recentNewTab||[]){const choice=button(appearance.kind==='image'?'Recent image':'Recent '+appearance.kind,()=>{for(const key of ['kind','color','gradient','asset','position','fit','dim','blur','gradient_start','gradient_end','gradient_angle'])draft[key]=({...defaults(),...appearance})[key];upload=null;openDraftReset();});background(choice,appearance);presets.append(choice);}sections[0].append(node('h4','Stride & recent backgrounds'),presets);
    for(const color of controls.querySelectorAll('input[type=color]')){const hex=node('input');hex.value=color.value;hex.maxLength=7;hex.dataset.colorHex='true';hex.setAttribute('aria-label',(color.getAttribute('aria-label')||'Color')+' hex');hex.oninput=()=>{if(/^#[0-9a-f]{6}$/i.test(hex.value)){color.value=hex.value;color.dispatchEvent(new Event('input'));}paintDraft();};color.addEventListener('input',()=>hex.value=color.value);color.parentNode.append(hex);}
    const blur=node('input');blur.type='range';blur.min='0';blur.max='20';blur.value=String(draft.blur||0);blur.setAttribute('aria-label','Background blur');blur.oninput=()=>{draft.blur=Number(blur.value);paintDraft();};const blurLabel=node('label','Background blur','ntp-control');blurLabel.append(blur);sections[4].append(blurLabel,node('p','Dimming and blur affect the wallpaper only. Text and controls stay clear.','ntp-note'));
    const styles=node('div',undefined,'ntp-search-choices');for(const [id,label]of[['classic','Classic'],['minimal','Minimal'],['pill','Soft rounded']]){const choice=button(label,()=>{draft.search_style=id;box.querySelector('[aria-label="Search field"]').value=id;paintDraft();});choice.dataset.style=id;choice.append(node('span','Search or enter a website','ntp-search-example'));styles.append(choice);}sections[2].append(styles);
    sections[3].append(node('p','Manage favorites using Add shortcut or the Edit control on each saved shortcut. Reorder by dragging or using Move earlier/later.','ntp-note'));
    const wallpaperLayer=node('div',undefined,'ntp-preview-wallpaper');preview.prepend(wallpaperLayer);const shortcutPreview=node('div',undefined,'ntp-preview-shortcuts');for(const favorite of(state.favorites||[]).slice(0,4)){const tile=node('span',undefined,'ntp-preview-tile'),image=node('img');try{image.src=new URL('/favicon.ico',favorite.url).href;image.referrerPolicy='no-referrer';image.alt='';image.onerror=()=>image.replaceWith(glyph('grid'));tile.append(image,node('small',favorite.title));shortcutPreview.append(tile);}catch{}}if(!shortcutPreview.children.length)shortcutPreview.append(glyph('plus'),node('small','Add shortcut'));preview.append(shortcutPreview);
    for(let i=0;i<sections.length;i++){sections[i].hidden=i!==0;nav.children[i].setAttribute('aria-selected',String(i===0));}
    const dirty=node('span','','ntp-dirty');foot.prepend(dirty);foot.append(error);box.replaceChildren(head,note,workspace,foot);nav.onkeydown=event=>{if(['ArrowDown','ArrowUp','ArrowRight','ArrowLeft'].includes(event.key)){event.preventDefault();const index=[...nav.children].indexOf(document.activeElement),next=(index+(event.key==='ArrowUp'||event.key==='ArrowLeft'?-1:1)+categories.length)%categories.length;nav.children[next].click();nav.children[next].focus();}};
  }
  function openDraftReset() {
    // Rebuild control values without persisting until Apply.
    const clean=cleanDraft,old=state;state={...state,newTab:draft};openCustomizer();state=old;cleanDraft=clean;paintDraft();
  }
  function update(next) {
    const differentTab=state&&state.active!==next.active;
    state=next;
    if(!host||!host.children.length)return;
    if(differentTab) { close(); search.value=''; }
    const engine=engines[state.preferences.search_engine]||'your search engine';
    search.placeholder='Search with '+engine+' or enter a website';search.setAttribute('aria-label',search.placeholder);
    const key=JSON.stringify(state.favorites||[]);if(key!==favoritesKey){favoritesKey=key;drawFavorites();}
    if(drawer&&wasBusy&&!state.newTabBusy){wasBusy=false;if(state.status?.startsWith('New-tab appearance saved')||state.status?.startsWith('Appearance applied'))close();else{announce(state.status||'Could not apply this background.');paintDraft();}}
    if(!drawer){background(stage,state.newTab||defaults());appearance(state.newTab||defaults());}
  }
  function render(parent,next,helpers) {
    api=helpers;host=parent;state=next;favoritesKey='';drawer=false;draft=null;wasBusy=false;
    host.className='newtab-host';stage=node('div',undefined,'ntp-background');
    const foreground=node('section',undefined,'ntp-foreground'),center=node('div',undefined,'ntp-center');
    center.append(node('h1','stride.','ntp-wordmark'));
    const form=node('form',undefined,'ntp-search');search=node('input');search.autocomplete='off';search.spellcheck=false;search.id='newtabSearch';
    const submit=button('',()=>{});submit.type='submit';submit.title='Search or navigate';submit.setAttribute('aria-label',submit.title);submit.append(glyph('search'));form.append(search,submit);
    form.onsubmit=e=>{e.preventDefault();if(search.value.trim())api.send('navigate',{value:search.value});};center.append(form);
    favorites=node('div',undefined,'ntp-favorites');favorites.setAttribute('aria-label','Favorites');center.append(favorites);
    const customize=button('',openCustomizer,'ntp-customize');customize.setAttribute('aria-label',"Customize Stride’s New Tab Screen");customize.title="Customize Stride’s New Tab Screen";customize.append(glyph('settings'),node('span',"Customize Stride’s New Tab Screen"));foreground.append(customize);
    if(state.private)center.append(node('p','Private Mode · History stays off. Downloaded files remain on disk.','ntp-private'));
    if(state.private)center.append(node('p','Websites and network administrators can still see your activity.','ntp-private'));foreground.append(center);panel=node('div',undefined,'ntp-panel-overlay');panel.hidden=true;
    const panelBody=node('section',undefined,'ntp-panel');panelBody.setAttribute('role','dialog');panelBody.setAttribute('aria-modal','true');panelBody.setAttribute('aria-label','Customize new tab');panel.append(panelBody);
    modal=node('div',undefined,'ntp-modal-overlay');modal.hidden=true;const dialog=node('section',undefined,'ntp-favorite-dialog');dialog.setAttribute('role','dialog');dialog.setAttribute('aria-modal','true');dialog.setAttribute('aria-label','Favorite');modal.append(dialog);modal.onclick=e=>{if(e.target===modal)close();};
    host.append(stage,foreground,panel,modal);update(next);
  }
  window.StrideNewTab={render,update,close,hasUnsaved,requestClose,defaults,gradients,assetUrl};
})();
