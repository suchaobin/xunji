// Optional release test, no third-party modules. Reads only the two local build products.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';

const html=readFileSync(process.argv[2]||'xunji.html','utf8');
const trace=readFileSync(process.argv[3]||'view-trace.tsv','utf8').trim().split(/\r?\n/);
const script=html.match(/<script>([\s\S]*)<\/script>/)[1];
assert.ok(html.includes("'sha256-"+createHash('sha256').update(script).digest('base64')+"'"));
const wasm=Buffer.from(script.match(/const raw = '([A-Za-z0-9+/=]+)'/)[1],'base64');
const module=new WebAssembly.Module(wasm);
assert.deepEqual(WebAssembly.Module.imports(module).map(i=>i.module+'.'+i.name).sort(),
  ['view.begin','view.control','view.end','view.fill','view.label','view.line','view.shade','view.terrain']);
let summary='', labels=[], controls=[];
const read=(p,n)=>Buffer.from(api.memory.buffer,p,n).toString('utf8');
const api=new WebAssembly.Instance(module,{view:{
  begin(w,h,bg,ink,dark,page,modal,p,n){summary=read(p,n);labels=[];controls=[];},
  fill(){},line(){},end(){},shade(){},
  terrain(x,y,w,h,p,iw,ih,sx,sy,sw,sh){
    assert.ok(w>0 && h>0 && iw>0 && ih>0 && p>0 && sw>0 && sh>0);
    assert.ok(sx>=0 && sy>=0 && sx+sw<=iw && sy+sh<=ih);
    assert.ok(p+2*iw*ih<=api.memory.buffer.byteLength);
  },
  label(x,y,w,h,p,n){labels.push(read(p,n));},
  control(i,kind,id,x,y,w,h,flags,np,n,vp,vn){controls.push([read(np,n),read(vp,vn),flags&1].join('~'));}
}}).exports;
for(const [i,row] of trace.entries()){
  const [command,compact,native,expected,buttons]=row.split('\t');
  const [action,index,...rest]=command.split(' ');
  if(action==='click'){
    // Reproduce a browser resize before looking up a control by index.
    // The desktop layout has an additional large-map toggle.
    api.render(+compact);
    assert.ok(controls[+index]?.endsWith('~1'),'missing or disabled control on step '+i);
    api.activate(+index);
  }
  else if(action==='input'){
    const bytes=Buffer.from(rest.join(' '),'utf8');
    new Uint8Array(api.memory.buffer,api.input_ptr(),bytes.length).set(bytes);
    api.edit(+index,bytes.length);
  }else assert.equal(action,'start');
  api.render(+compact);
  assert.equal(summary,native,'summary differs on step '+i);
  assert.equal(labels.join('|'),expected,'labels differ on step '+i);
  assert.equal(controls.join('|'),buttons,'control states differ on step '+i);
}
console.log('PASS: native and Wasm agree on '+trace.length+' frames. Embedded script digest and Wasm imports verified.');
