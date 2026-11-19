"""Offline shell-only comparison against the preserved source baseline (not engine RAM).
Run using Python from the project root. Creates disposable Chromium stores in build-tools.
"""
from pathlib import Path
import base64,html,json,subprocess,time,uuid,hashlib,statistics
project=Path.cwd().resolve();baseline=Path((project/'build-tools/overhaul-baseline-path.txt').read_text(encoding='utf-8-sig').strip())
chrome=Path(r'C:\Program Files\Google\Chrome\Application\chrome.exe')
base=dict(tabs=[dict(id=i,title=f'Synthetic tab {i}',url='stride://newtab',space=1,pinned=False) for i in range(1,31)],active=1,space=1,split=None,closed=[],internal='stride://newtab',url='stride://newtab',theme='dark',preferences=dict(layout='horizontal',sidebar_open=False,sidebar_collapsed=False,accent='#a6cfff',search_engine='bing',suggestions=False),spaces=[dict(id=1,name='Synthetic',color='#a6cfff')],groups=[],bookmarks=[],history=[],downloads=[],folders=[],bookmarkFolders=[],passwords=[],permissions=[],prompts=[],extensions=[],favorites=[],private=False,restore=True,status='',newTabBusy=False,onboardingComplete=True,currentProfile=dict(id='default',name='Synthetic',icon='orbit'),profiles=[],newTab=dict(kind='default',color='#101722',gradient='midnight',asset=None,position='center',fit='cover',dim=0,search_style='pill',search_width=440,show_search=True,show_favorites=True,favorite_style='comfortable'))
sources=['assets/stride-icon.js','src/icons.js','src/settings-ui.js','src/themes-ui.js','src/newtab.js','src/import-ui.js','src/address.js','src/product-ui.js','src/vault-ui.js','src/downloads-ui.js','src/password-import-ui.js','src/credentials-ui.js','src/extensions-ui.js','src/developer-tools.js','src/lens-ui.js','src/shell.js']
measure="""(()=>{const root=document.getElementById('tabstrip');let replacements=0;const replace=root.replaceChildren.bind(root);root.replaceChildren=(...args)=>{replacements++;return replace(...args)};const initial=root.firstElementChild,times=[];for(let run=0;run<5;run++){const start=performance.now();for(let i=0;i<500;i++){window.__base.status='Synthetic status '+run+' '+i;window.updateState(window.__base)}times.push(performance.now()-start)}const report={scope:'Offline Chromium shell only, 30 tabs, five runs of 500 status publications; not WebView2 or browsing CPU/RAM',milliseconds:times,tabStripReplacements:replacements,preservedFirstTab:initial===root.firstElementChild,viewport:[innerWidth,innerHeight]};const out=document.createElement('pre');out.id='benchmarkResult';out.textContent=JSON.stringify(report);document.body.append(out)})();"""
reports={}
for label,root in [('baseline',baseline),('current',project)]:
 fixture=project/'build-tools'/('shell-benchmark-'+label+'-'+uuid.uuid4().hex);fixture.mkdir()
 document=(root/'src/shell.html').read_text(encoding='utf-8-sig')
 for marker,name in [('NEWTAB_STYLE','newtab.css'),('PRODUCT_STYLE','product.css'),('CHROME_STYLE','chrome.css')]:document=document.replace('/*'+marker+'*/',(root/'src'/name).read_text(encoding='utf-8-sig'))
 for name in ['developer-tools.css','lens.css','themes.css','customization.css','settings.css']:
  path=root/'src'/name
  if path.exists():document=document.replace('</style>',path.read_text(encoding='utf-8-sig')+'</style>')
 script='window.__base='+json.dumps(base)+';window.chrome={webview:{postMessage:raw=>{if(JSON.parse(raw).name==="ready")window.updateState(window.__base)}}};'
 presets=root/'src/themes.json'
 if presets.exists():script+='window.STRIDE_THEME_PRESETS='+presets.read_text(encoding='utf-8')+';'
 for source in sources:
  path=root/source
  if path.exists():script+='\n'+path.read_text(encoding='utf-8-sig')
 document=document.replace('/*APP_SCRIPT*/',script+'\n'+measure);page=fixture/'benchmark.html';page.write_text(document,encoding='utf-8')
 process=subprocess.run([str(chrome),'--headless','--disable-gpu','--in-process-gpu','--no-sandbox','--host-resolver-rules=MAP * 127.0.0.1','--window-size=1280,850','--virtual-time-budget=12000','--user-data-dir='+str(fixture/'Chromium'),'--dump-dom',page.as_uri()],capture_output=True,timeout=55,creationflags=subprocess.CREATE_NO_WINDOW)
 (fixture/'chromium.log').write_bytes(process.stderr);(fixture/'dom.html').write_bytes(process.stdout)
 import re
 match=re.search(r'<pre id="benchmarkResult"[^>]*>(.*?)</pre>',process.stdout.decode('utf-8',errors='replace'),re.S)
 if not match:raise RuntimeError('No benchmark result: '+str(fixture))
 report=json.loads(html.unescape(match.group(1)));report['medianMilliseconds']=statistics.median(report['milliseconds']);report['shellSHA256']=hashlib.sha256((root/'src/shell.js').read_bytes()).hexdigest();report['artifacts']=str(fixture);reports[label]=report
out=project/'validation/overhaul-unreleased/shell-benchmark.json';out.write_text(json.dumps(reports,indent=2),encoding='utf-8')
print(json.dumps(reports,indent=2))
