// stand-ins for Amazon: S3, SQS, Secrets Manager, STS, Bedrock. Every signature is checked with Amazon's own library
import http from 'http'; import {SignatureV4} from '@smithy/signature-v4'; import {Sha256} from '@aws-crypto/sha256-js'; import {createHash} from 'crypto';
const files=new Map(); let jobs=[]; let bad=0, seen=0, busy=1;
const KEYS={AKTEST:{secretAccessKey:'sec/ret+key'},ASIAWEB:{secretAccessKey:'websecret',sessionToken:'web//token=='}, ASIAECS:{secretAccessKey:'ecssecret',sessionToken:'ecs-token'}};
http.createServer(async(q,r)=>{const parts=[]; for await(const c of q)parts.push(c); const body=Buffer.concat(parts); const send=(c,b,h={})=>{r.writeHead(c,h); r.end(b);};
 const u=new URL('http://x'+q.url);
 if(u.pathname==='/creds') return q.headers.authorization==='ecs-pass'?send(200,JSON.stringify({AccessKeyId:'ASIAECS',SecretAccessKey:'ecssecret',Token:'ecs-token',Expiration:new Date(Date.now()+3.6e6).toISOString()})):send(403,'no');
 if(body.toString().startsWith('Action=AssumeRoleWithWebIdentity')){const p=new URLSearchParams(body.toString()); return p.get('WebIdentityToken')==='k8s-token'&&p.get('RoleArn')==='arn:aws:iam::1:role/shop'?send(200,`<AssumeRoleWithWebIdentityResponse><Credentials><AccessKeyId>ASIAWEB</AccessKeyId><SecretAccessKey>websecret</SecretAccessKey><SessionToken>web//token==</SessionToken><Expiration>${new Date(Date.now()+3.6e6).toISOString()}</Expiration></Credentials></AssumeRoleWithWebIdentityResponse>`):send(403,'<Message>no</Message>');}
 if(u.pathname==='/end'){send(200,`seen ${seen} bad ${bad}`);process.exit();}
 const a=q.headers.authorization||''; seen++;
 if(a==='Bearer bedrock-key'){} else {
  const m=a.match(/Credential=([^/]+)\/(\d+)\/([^/]+)\/([^/]+)\/aws4_request, SignedHeaders=([^,]+), Signature=(\w+)/); if(!m||!KEYS[m[1]]){bad++;return send(403,'<Message>no key</Message>');}
  const heads={}; for(const h of m[5].split(';')) heads[h]=q.headers[h];
  const d=q.headers['x-amz-date']; const when=new Date(`${d.slice(0,4)}-${d.slice(4,6)}-${d.slice(6,8)}T${d.slice(9,11)}:${d.slice(11,13)}:${d.slice(13,15)}Z`);
  const s=new SignatureV4({credentials:{accessKeyId:m[1],...KEYS[m[1]]},region:m[3],service:m[4],sha256:Sha256,uriEscapePath:m[4]!=='s3',applyChecksum:m[4]==='s3'});
  const query={}; for(const [k,v] of u.searchParams) query[k]=v; delete heads['x-amz-date']; const tk=heads['x-amz-security-token']; delete heads['x-amz-security-token'];
  const signed=await s.sign({method:q.method,protocol:'http:',hostname:'localhost',path:q.url.split('?')[0],query,headers:heads,body},{signingDate:when});
  const want=signed.headers.authorization||signed.headers.Authorization;
  if(!want.endsWith('Signature='+m[6])||m[4]==='s3'&&q.headers['x-amz-content-sha256']!==createHash('sha256').update(body).digest('hex')||(KEYS[m[1]].sessionToken&&tk!==KEYS[m[1]].sessionToken)){bad++; console.log('BAD',q.method,q.url,want,a); return send(403,'<Message>wrong signature</Message>');}
 }
 const t=q.headers['x-amz-target'];
 if(t){const j=JSON.parse(body); if(t.endsWith('GetSecretValue')){ if(busy-->0) return send(503,'{"message":"busy"}'); return send(200,JSON.stringify({SecretString:'pass "word" for '+j.SecretId}));}
  if(t.endsWith('SendMessage')){jobs.push({MessageId:'1',ReceiptHandle:'r/'+jobs.length,Body:j.MessageBody}); return send(200,'{"MessageId":"1"}');}
  if(t.endsWith('ReceiveMessage')) return send(200,JSON.stringify(jobs.length?{Messages:[jobs[0]]}:{}));
  if(t.endsWith('DeleteMessage')){jobs=jobs.filter(x=>x.ReceiptHandle!==j.ReceiptHandle); return send(200,'{}');}}
 if(u.pathname.startsWith('/model/')){const j=JSON.parse(body); return send(200,JSON.stringify({output:{message:{role:'assistant',content:[{text:`[${decodeURIComponent(u.pathname.split('/')[2])}] ${j.messages[0].content[0].text} / ${j.system?.[0].text} / ${j.inferenceConfig.maxTokens}`}]}},stopReason:'end_turn'}));}
 const p=decodeURIComponent(u.pathname);
 if(u.searchParams.get('list-type')){const ks=[...files.keys()].filter(k=>k.startsWith(p+u.searchParams.get('prefix'))).map(k=>k.slice(p.length)); const tok=u.searchParams.get('continuation-token'); const i=tok?+tok:0; return send(200,`<ListBucketResult>${ks.slice(i,i+1).map(k=>`<Contents><Key>${k.replace(/&/g,'&amp;')}</Key></Contents>`).join('')}${ks.length>i+1?`<NextContinuationToken>${i+1}</NextContinuationToken>`:''}</ListBucketResult>`);}
 if(q.method==='PUT'){files.set(p,body); if(p.endsWith('co.csv')) files.set(p+'2',body); return send(200,'');}
 if(q.method==='DELETE'){files.delete(p); return send(204,'');}
 return files.has(p)?send(200,files.get(p)):send(404,'<Error><Message>no such key</Message></Error>');
}).listen(4990,'127.0.0.1',()=>console.log('up'));
const stop=()=>{console.log('seen',seen,'bad',bad);process.exit()}; process.on('SIGTERM',stop); setInterval(()=>{},1000);
