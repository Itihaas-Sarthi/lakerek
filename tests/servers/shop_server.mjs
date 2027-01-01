import http from 'http'; import os from 'os'; import crypto from 'crypto'; import {spawn} from 'child_process';
const [exe]=process.argv.slice(2);
const rsa=crypto.generateKeyPairSync('rsa',{modulusLength:2048}), ec=crypto.generateKeyPairSync('ec',{namedCurve:'P-256'}), bad=crypto.generateKeyPairSync('rsa',{modulusLength:2048}), rsa4=crypto.generateKeyPairSync('rsa',{modulusLength:4096});
let asks=0;
const idp=http.createServer((q,r)=>{asks++; r.setHeader('content-type','application/json');
 if(q.url.includes('openid')) r.end(JSON.stringify({issuer:'http://localhost:4977',jwks_uri:'http://localhost:4977/keys'}));
 else r.end(JSON.stringify({keys:[{...rsa.publicKey.export({format:'jwk'}),kid:'r1',use:'sig',alg:'RS256'},{...ec.publicKey.export({format:'jwk'}),kid:'e1',use:'sig'},{...rsa4.publicKey.export({format:'jwk'}),kid:'r4',use:'sig'}]}));}).listen(4977,'localhost');
const b=x=>Buffer.from(typeof x==='string'?x:JSON.stringify(x)).toString('base64url');
const now=()=>Math.floor(Date.now()/1000);
function tok(alg,kid,key,over={}){const p=b({alg,kid,typ:'JWT'})+'.'+b({iss:'http://localhost:4977',aud:'shop-app',sub:'u1',email:'asha@x.com',exp:now()+600,...over});
 const s=alg==='ES256'?crypto.sign('sha256',Buffer.from(p),{key,dsaEncoding:'ieee-p1363'}):alg==='HS256'?crypto.createHmac('sha256',key).update(p).digest():alg==='none'?Buffer.alloc(0):crypto.sign('sha256',Buffer.from(p),key); return p+'.'+s.toString('base64url');}
const U='http://127.0.0.1:4978';
let fails=0; const ok=(n,c,x='')=>{ if(!c)fails++; console.log((c?'ok   ':'FAIL ')+n+(c?'':' '+x)); };
const get=async(p,t,o={})=>{const r=await fetch(U+p,{...o,headers:{...(t?{authorization:'Bearer '+t}:{}),...o.headers}}); return [r.status,await r.text(),r.headers];};
const srv=spawn(exe,[],{env:{...process.env},stdio:['ignore','pipe','pipe']}); let log='',out=''; srv.stderr.on('data',d=>log+=d); srv.stdout.on('data',d=>out+=d);
for(let i=0;i<240&&srv.exitCode===null;i++){try{await fetch(U+'/health');break;}catch{await new Promise(r=>setTimeout(r,250));}}
if(srv.exitCode!==null){ console.log('the server ended by itself:',srv.exitCode,out,log); if(process.platform==='win32') console.log((await import('child_process')).spawnSync('where',['sqlite3.dll','winsqlite3.dll']).stdout+''); }
let r=await get('/health'); ok('health',r[0]===200&&r[1].includes('ok'),r[1]);
r=await get('/items'); ok('items',r[0]===200&&r[1].includes('mug'),r[1]);
r=await get('/me'); ok('no token 401',r[0]===401,r[0]+r[1]);
r=await get('/me',tok('RS256','r1',rsa.privateKey)); ok('RS256',r[0]===200&&r[1].includes('asha@x.com'),r[0]+r[1]);
r=await get('/me',tok('RS256','r4',rsa4.privateKey)); ok('RS256 4096',r[0]===200,r[0]+r[1]);
let e=0; for(let i=0;i<40;i++){r=await get('/mail',tok('ES256','e1',ec.privateKey,{sub:'u'+i})); if(r[0]===200)e++;} ok('ES256 x40',e===40,e);
e=0; for(let i=0;i<40;i++){r=await get('/mail',tok('RS256','r1',rsa.privateKey,{sub:'u'+i})); if(r[0]===200)e++;} ok('RS256 x40',e===40,e);
for(const [n,t] of Object.entries({wrongkey:tok('RS256','r1',bad.privateKey),old:tok('RS256','r1',rsa.privateKey,{exp:now()-100}),otherapp:tok('RS256','r1',rsa.privateKey,{aud:'other'}),otheriss:tok('RS256','r1',rsa.privateKey,{iss:'https://evil.com'}),none:tok('none','r1'),noexp:tok('RS256','r1',rsa.privateKey,{exp:undefined}),later:tok('RS256','r1',rsa.privateKey,{nbf:now()+500}),hsWithPublic:tok('HS256','r1',rsa.publicKey.export({type:'spki',format:'pem'})),newkid:tok('RS256','zz',rsa.privateKey),junk:'a.b.c',changed:tok('RS256','r1',rsa.privateKey).replace(/^([^.]+)\.[^.]+/,(m,a)=>a+'.'+b({iss:'http://localhost:4977',aud:'shop-app',sub:'boss',exp:now()+600}))})){ r=await get('/me',t); ok('refuses '+n,r[0]===401,r[0]+r[1]); }
const post=(t,n='pen')=>get('/items',t,{method:'POST',body:JSON.stringify({id:0,name:n,price:5}),headers:{'content-type':'application/json'}});
r=await post(tok('RS256','r1',rsa.privateKey)); ok('403 without role',r[0]===403,r[0]+r[1]);
r=await post(tok('RS256','r1',rsa.privateKey,{roles:['admin']})); ok('admin adds',r[0]===200,r[0]+r[1]);
r=await post(tok('RS256','r1',rsa.privateKey,{realm_access:{roles:['stock']}})); ok('keycloak roles',r[0]===200,r[0]+r[1]);
r=await get('/token'); const own=r[1]; r=await post(own,'own'); ok('own token',r[0]===200,r[0]+r[1]);
r=await get('/me',own.slice(0,-3)+'abc'); ok('own token changed',r[0]===401,r[0]+r[1]);
r=await get('/shop',null,{headers:{'x-request-id':'abc-1'}}); ok('request id',r[1].includes('abc-1')&&r[2].get('x-request-id')==='abc-1',r[1]);
r=await get('/metrics'); ok('metrics need key',r[0]===401,r[0]);
r=await get('/metrics','metrics-key'); ok('metrics',r[1].includes('items_added_total 3')&&r[1].includes('path="/items"'),r[1].slice(0,600));
// all cores
let t=performance.now(); await get('/work'); const one=performance.now()-t; t=performance.now(); await Promise.all(Array.from({length:8},()=>get('/work'))); const eight=performance.now()-t; ok(`8 at once: one ${one|0} ms, eight ${eight|0} ms`,eight<one*Math.max(4,8/(os.availableParallelism()/2)*1.3));
// readers beside writers
t=performance.now(); let n=0,badr=0; const till=Date.now()+3000;
await Promise.all([...Array.from({length:12},async()=>{while(Date.now()<till){const r=await get('/items'); n++; if(r[0]!==200)badr++;}}),...Array.from({length:3},async(_,i)=>{while(Date.now()<till){const r=await post(own,'w'+i); n++; if(r[0]!==200)badr++;}}),(async()=>{while(Date.now()<till){await get('/visit');n++;}})()]);
ok(`${n/3|0} answers a second, ${badr} bad`,badr===0);
r=await get('/items'); const rows=JSON.parse(r[1]).length; r=await get('/metrics','metrics-key'); ok('every add is there',r[1].includes(`items_added_total ${rows-1}`),rows+r[1].match(/items_added.*/g));
const last=get('/work'); await new Promise(r=>setTimeout(r,5));
ok('json log',log.trim().split('\n').filter(l=>l.startsWith('{')).every(l=>JSON.parse(l).time),log.slice(0,300)); console.log(log.split('\n')[0]);
console.log('idp asked',asks);
if(process.platform!=='win32'){srv.kill('SIGTERM'); const [a,c]=await Promise.all([last,new Promise(r=>srv.on('exit',r))]); ok('safe stop',a[0]===200&&c===0,a[0]+' '+c);} else {await last; srv.kill();}
console.log(fails?fails+' FAILED':'ALL OK'); console.log(out); idp.close(); process.exit(fails?1:0);
