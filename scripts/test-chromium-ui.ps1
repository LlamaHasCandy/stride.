param([string]$ProjectDirectory=(Join-Path $PSScriptRoot '..'),[int]$WindowWidth=1280,[int]$WindowHeight=850,[ValidateSet('newtab','extensions','developer','lens','customizer','themes','settings')][string]$PreviewPage='newtab',[ValidatePattern('^[a-zA-Z0-9_-]{1,80}$')][string]$RunLabel='')
$ErrorActionPreference='Stop'
$project=[IO.Path]::GetFullPath($ProjectDirectory)
$root=Join-Path $project ('build-tools\stride-ui-preview-'+$WindowWidth)
if($WindowHeight -ne 850){$root+='-'+$WindowHeight}
if($PreviewPage -ne 'newtab'){$root+='-'+$PreviewPage}
if($RunLabel){$root+='-'+$RunLabel}
New-Item -ItemType Directory -Force -Path $root | Out-Null
$base=@{
 tabs=@(@{id=1;title='New tab';url='stride://newtab';space=1;pinned=$false},@{id=2;title='Example';url='https://example.com';space=1;pinned=$true});
 active=1;space=1;split=$null;closed=@();internal='stride://newtab';url='stride://newtab';theme='dark';
 preferences=@{layout='horizontal';sidebar_open=$false;sidebar_collapsed=$false;accent='#a6cfff';search_engine='bing';suggestions=$false};
 spaces=@(@{id=1;name='Personal';color='#a6cfff'},@{id=2;name='Work';color='#16806a'});groups=@();bookmarks=@();history=@();downloads=@();folders=@();bookmarkFolders=@();passwords=@();permissions=@();prompts=@();extensions=@();favorites=@();newTab=@{kind='default';color='#101722';gradient='midnight';asset=$null;position='center';fit='cover';dim=0;search_style='pill';search_width=440;show_search=$true;show_favorites=$true;favorite_style='comfortable'};private=$false;restore=$true;status='';newTabBusy=$false
} | ConvertTo-Json -Depth 10 -Compress
$bootstrap='window.__messages=[];window.__base='+$base+';window.chrome=window.chrome||{};window.chrome.webview={postMessage:raw=>{const m=JSON.parse(raw);window.__messages.push(m);if(m.name==="ready")window.updateState(structuredClone(window.__base));}};'
$html=[IO.File]::ReadAllText((Join-Path $project 'src\shell.html')).Replace('/*NEWTAB_STYLE*/',[IO.File]::ReadAllText((Join-Path $project 'src\newtab.css'))).Replace('/*PRODUCT_STYLE*/',[IO.File]::ReadAllText((Join-Path $project 'src\product.css'))).Replace('/*CHROME_STYLE*/',[IO.File]::ReadAllText((Join-Path $project 'src\chrome.css')))
$html=$html.Replace('</style>',([IO.File]::ReadAllText((Join-Path $project 'src\developer-tools.css'))+'</style>'))
$html=$html.Replace('</style>',([IO.File]::ReadAllText((Join-Path $project 'src\lens.css'))+[IO.File]::ReadAllText((Join-Path $project 'src\themes.css'))+[IO.File]::ReadAllText((Join-Path $project 'src\customization.css'))+[IO.File]::ReadAllText((Join-Path $project 'src\settings.css'))+'</style>'))
$wallpaper='data:image/png;base64,'+[Convert]::ToBase64String([IO.File]::ReadAllBytes((Join-Path $project 'wfwefewfwef V2.png')))
$bootstrap+='window.STRIDE_WALLPAPER='+($wallpaper|ConvertTo-Json -Compress)+';';
$uploadSource=[IO.File]::ReadAllText((Join-Path $project 'src\lens-upload.js')).Replace('/*LENS_UPLOAD_SETTINGS*/','settings')
$bootstrap+='window.__lensUploadRunner=function(location,document,File,DataTransfer,Event,atob,globalThis,setTimeout,settings){return ('+$uploadSource+');};'
$agentSource=[IO.File]::ReadAllText((Join-Path $project 'src\credential-agent.js')).Replace('/*CREDENTIAL_SETTINGS*/','credentialSettingsValue')
$bootstrap+='window.__credentialAgentRunner=function(window,location,document,globalThis,credentialSettingsValue){return ('+$agentSource+');};'
$bootstrap+='window.STRIDE_THEME_PRESETS='+[IO.File]::ReadAllText((Join-Path $project 'src\themes.json'))+';'
$app=$bootstrap
if($PreviewPage -ne 'newtab'){
    $app+='const previewTimer=setInterval(()=>{if(document.body.dataset.testResult!=="passed")return;clearInterval(previewTimer);const preview=structuredClone(window.__base);preview.onboardingComplete=true;preview.currentProfile={id:"default",name:"Personal",icon:"orbit"};preview.profiles=[preview.currentProfile];'
    switch($PreviewPage){
        'extensions'{$app+='preview.url=preview.internal="stride://extensions";preview.extensionReview={token:"preview",name:"Research notes",version:"1.0",permissions:["storage","activeTab","https://example.test/*"],optional:["tabs"]};'}
        'developer'{$app+='preview.developerTools={dock:"right",target:2,results:{elements:{root:{nodeName:"#document",children:[{nodeName:"HTML",children:[{nodeName:"HEAD"},{nodeName:"BODY",children:[{nodeName:"MAIN",attributes:["class","content"]}]}]}]}}},network:[],console:[]};'}
        'lens'{$app+='preview.lens={token:"preview",tab:1,image:window.STRIDE_WALLPAPER.split(",")[1]};'}
        'themes'{$app+='preview.url=preview.internal="stride://settings";preview.browserTheme={selected:"ocean",custom:[]};'}
        'settings'{$app+='preview.url=preview.internal="stride://settings";'}
    }
    $app+='window.updateState(preview);'
    if($PreviewPage -eq 'customizer'){$app+='document.querySelector(".ntp-customize").click();'}
    $app+='},40);'
}
foreach($source in @('assets\stride-icon.js','assets\lens-icons.js','src\icons.js','src\settings-ui.js','src\themes-ui.js','src\newtab.js','src\import-ui.js','src\address.js','src\product-ui.js','src\vault-ui.js','src\downloads-ui.js','src\password-import-ui.js','src\credentials-ui.js','src\extensions-ui.js','src\developer-tools.js','src\lens-ui.js','src\shell.js','scripts\chromium-ui-test.js')){$app += [Environment]::NewLine+[IO.File]::ReadAllText((Join-Path $project $source))}
$html=$html.Replace('<script>/*APP_SCRIPT*/','<script>addEventListener("error",e=>{const p=document.createElement("pre");p.id="testResult";p.textContent=JSON.stringify({passed:false,error:e.message,line:e.lineno});document.body.append(p)});</script><script>/*APP_SCRIPT*/')
$html=$html.Replace('/*APP_SCRIPT*/',$app)
$path=Join-Path $root 'acceptance.html';[IO.File]::WriteAllText($path,$html,[Text.UTF8Encoding]::new($false))
$chrome='C:\Program Files\Google\Chrome\Application\chrome.exe'
if(-not(Test-Path -LiteralPath $chrome)){throw 'Chrome is required for this optional Chromium DOM test.'}
# --no-sandbox is only for this local synthetic harness inside the managed Codex sandbox.
# It is never passed to Stride or WebView2. DNS is blocked for deterministic offline tests.
$arguments=@('--headless','--disable-gpu','--in-process-gpu','--no-sandbox','--hide-scrollbars','--disable-threaded-animation','--run-all-compositor-stages-before-draw',('--window-size='+$WindowWidth+','+$WindowHeight),'--virtual-time-budget=20000','--host-resolver-rules="MAP * 127.0.0.1"',('--user-data-dir="'+(Join-Path $root ('chrome-test-'+[guid]::NewGuid().ToString('N')))+'"'),'--dump-dom',('--screenshot="'+(Join-Path $root 'new-tab.png')+'"'),('"file:///'+$path.Replace('\','/')+'"'))
$process=Start-Process -FilePath $chrome -ArgumentList $arguments -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $root 'acceptance-dom.html') -RedirectStandardError (Join-Path $root 'chromium.log')
if(-not $process.WaitForExit(45000)){$process.Kill();throw 'Chromium test timed out.'}
$match=$null
for($attempt=0;$attempt -lt 40;$attempt++) {
    try {
        $stream=[IO.File]::Open((Join-Path $root 'acceptance-dom.html'),[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::ReadWrite)
        $reader=[IO.StreamReader]::new($stream)
        try { $dom=$reader.ReadToEnd() } finally { $reader.Dispose() }
        $match=[regex]::Match($dom,'<pre id="testResult"[^>]*>(.*?)</pre>',[Text.RegularExpressions.RegexOptions]::Singleline)
        if($match.Success){break}
    } catch [IO.IOException] {}
    Start-Sleep -Milliseconds 100
}
if(-not $match.Success){$progress=[regex]::Match($dom,'data-last-check="([^"]*)"').Groups[1].Value;throw ('No Chromium UI test result; last completed check: '+$progress+'. Inspect chromium.log and acceptance-dom.html.')}
$result=[Net.WebUtility]::HtmlDecode($match.Groups[1].Value)
[IO.File]::WriteAllText((Join-Path $root 'result.json'),$result)
$inputs=@(Get-ChildItem -LiteralPath (Join-Path $project 'src') -File | Where-Object{$_.Extension -in @('.js','.css','.html','.json')} | ForEach-Object{[pscustomobject]@{path=$_.FullName;sha256=(Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash}})
[IO.File]::WriteAllText((Join-Path $root 'input-hashes.json'),($inputs|ConvertTo-Json -Depth 4))
$result
if(-not($result|ConvertFrom-Json).passed){throw 'Chromium UI acceptance failed.'}
