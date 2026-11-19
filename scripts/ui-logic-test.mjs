// Optional syntax check; use test-chromium-ui.ps1 for actual DOM acceptance.
import { readFileSync } from 'node:fs';
for (const file of ['shell.js','newtab.js','ui-self-test.js']) {
  new Function(readFileSync(new URL('../src/'+file,import.meta.url),'utf8'));
}
console.log(JSON.stringify({passed:true,scope:'JavaScript syntax only; run scripts/test-chromium-ui.ps1 for behavior.'}));
